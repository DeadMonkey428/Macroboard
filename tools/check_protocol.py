"""Prüft eine MacroBoard-Firmware gegen docs/protocol.md.

    python tools/check_protocol.py [--port COM14]
    python tools/check_protocol.py --persist          (Markierung speichern)
    python tools/check_protocol.py --persist-check    (nach Ab-/Anstecken: prüfen + Original zurück)
    python tools/check_protocol.py --events [SEK]     (Hand-Test: Tastenereignisse anzeigen)
"""
import argparse
import copy
import json
import os
import sys
import tempfile

import time

from macroboard_client import BoardClient, BoardError, ConnectionLost, find_board

BACKUP = os.path.join(tempfile.gettempdir(), "macroboard_check_backup.json")
MARKER = {"type": "combo", "codes": [104]}  # F13 auf Taste 9
failures = []


def check(name, cond, detail=""):
    print(("OK      " if cond else "FEHLER  ") + name + ("" if cond else "  " + str(detail)))
    if not cond:
        failures.append(name)


def expect_error(c, name, msg=None, raw=None):
    try:
        reply = c.send_raw(raw) if raw is not None else c.request(msg)
        check(name, reply.get("ok") is False and reply.get("error"), reply)
    except BoardError:
        check(name, True)
    except ConnectionLost as e:
        check(name, False, "keine Antwort: %s" % e)
    try:
        check(name + " -> Board antwortet weiter", c.hello()["ok"])
    except (BoardError, ConnectionLost) as e:
        check(name + " -> Board antwortet weiter", False, e)


def connect(port):
    c = BoardClient(port) if port else find_board()
    if c is None:
        print("FEHLER  kein MacroBoard gefunden")
        sys.exit(1)
    print("Board an", c.port)
    return c


def run(c):
    h = c.hello()
    check("hello v10", h.get("device") == "macroboard" and h.get("proto") == 10 and h.get("keys") == 9
          and isinstance(h.get("fw"), str), h)
    t = h.get("time_ms")
    check("hello time_ms 0..191999", type(t) is int and 0 <= t < 192000, t)
    displays = h.get("displays")
    check("hello displays", isinstance(displays, list) and all(type(k) is int and 0 <= k <= 8 for k in displays), h)
    check("hello update_mode", isinstance(h.get("update_mode"), bool), h)
    slots = h.get("oled_slots")
    check("hello oled_slots", isinstance(slots, list) and all(type(k) is int and 0 <= k <= 8 for k in slots), h)
    icon_checks(c, displays or [], h.get("update_mode"))
    file_checks(c)

    orig = c.get_config()
    check("get_config", len(orig.get("keys", [])) == 9 and isinstance(orig.get("leds"), dict), orig)
    try:
        _checks(c, orig)
    except BaseException:
        # Abbruch mitten im Lauf: Test-Config nicht im RAM des Boards stehen lassen
        try:
            c.set_config(orig, save=False)
        except Exception:
            pass
        raise


def icon_checks(c, displays, update_mode):
    import base64
    checker = bytes(0xAA if (i // 72) % 2 else 0x55 for i in range(360))  # Schachbrett
    data = base64.b64encode(checker).decode()
    no_display = next((k for k in range(9) if k not in displays), None)
    if no_display is not None:
        expect_error(c, "set_icon an Taste ohne Display", {"cmd": "set_icon", "key": no_display, "data": data})
    if not displays:
        print("        (keine Displays gemeldet – set_icon/clear_icon auf echten Displays übersprungen)")
        return
    k = displays[0]
    expect_error(c, "set_icon 359 Bytes", {"cmd": "set_icon", "key": k, "data": base64.b64encode(checker[:359]).decode()})
    expect_error(c, "set_icon kein Base64", {"cmd": "set_icon", "key": k, "data": "!!!"})
    try:
        r = c.send_raw((json.dumps({"cmd": "set_icon", "key": k, "data": data}) + "\n").encode())
        ok = r.get("ok") is True or (update_mode and r.get("error") == "update_mode")
        check("set_icon (Schachbrett auf Taste %d)" % (k + 1), ok, r)
        check("clear_icon", c.request({"cmd": "clear_icon", "key": k})["ok"])
    except (BoardError, ConnectionLost) as e:
        check("set_icon/clear_icon", False, e)


def file_checks(c):
    """Nur Fehlerfälle: ein erfolgreiches commit_files würde Firmware ersetzen und neu laden.
    set_oled_slots wird aus demselben Grund nicht geprüft. Hinterlässt höchstens lib/macroboard_check.txt.new."""
    import base64
    import zlib
    scratch = "lib/macroboard_check.txt"  # harmlos, falls ein Commit doch durchginge
    x = base64.b64encode(b"x").decode()
    for path in ("settings.toml", "code.py", "../main.py", "/main.py", "lib/../boot.py", "icons/0.bin"):
        expect_error(c, "write_file %s abgelehnt" % path, {"cmd": "write_file", "path": path, "offset": 0, "data": x})
    expect_error(c, "write_file offset passt nicht", {"cmd": "write_file", "path": scratch, "offset": 5, "data": x})
    try:
        c.request({"cmd": "write_file", "path": scratch, "offset": 0, "data": x})
    except BoardError:
        pass  # im Update-Modus Fehler; commit_files muss dann ebenso scheitern
    bad_crc = (zlib.crc32(b"x") ^ 1) & 0xFFFFFFFF
    expect_error(c, "commit_files falsche CRC32",
                 {"cmd": "commit_files", "files": [{"path": scratch, "size": 1, "crc32": bad_crc}]})


def _checks(c, orig):
    test = copy.deepcopy(orig)
    test["keys"][8] = {"type": "combo", "codes": [224, 225, 16]}
    test["keys"][7] = {"type": "consumer", "code": 233}
    test["keys"][6] = {"type": "host"}
    test["leds"] = dict(test["leds"], effect="static", brightness=40, press_color=None)
    c.set_config(test, save=False)
    check("set_config save:false + zurücklesen (inkl. host)", c.get_config() == test, c.get_config())

    extra = copy.deepcopy(test)
    extra["foo"] = 1
    extra["keys"][0] = dict(extra["keys"][0], label="x")
    extra["leds"]["bar"] = 2
    c.set_config(extra, save=False)
    check("unbekannte Felder werden verworfen", c.get_config() == test, c.get_config())

    leds = dict(test["leds"], effect="breathe")
    c.set_config({"leds": leds}, save=False)
    got = c.get_config()
    check("Teil-Config nur leds", got["leds"] == leds and got["keys"] == test["keys"], got)

    bad_keys = copy.deepcopy(test)
    expect_error(c, "kaputtes JSON", raw=b"{bad\n")
    expect_error(c, "unbekannter Befehl", {"cmd": "nope"})
    expect_error(c, "config fehlt", {"cmd": "set_config"})
    expect_error(c, "8 Einträge", {"cmd": "set_config", "config": {"keys": bad_keys["keys"][:8]}})
    for name, entry in (("Code 300", {"type": "combo", "codes": [300]}),
                        ("unbekannter Typ", {"type": "macro"})):
        k = copy.deepcopy(test["keys"])
        k[0] = entry
        expect_error(c, name, {"cmd": "set_config", "config": {"keys": k}})
    expect_error(c, "unbekannter Effekt", {"cmd": "set_config", "config": {"leds": dict(leds, effect="blink")}})
    colors = [[0, 0, 0]] * 8 + [[256, 0, 0]]
    expect_error(c, "Farbe 256", {"cmd": "set_config", "config": {"leds": dict(leds, colors=colors)}})
    expect_error(c, "save kein bool", {"cmd": "set_config", "config": {}, "save": "ja"})
    expect_error(c, "zu lange Zeile (3000 Bytes)", raw=b"x" * 3000 + b"\n")
    check("nach Fehlern Config unverändert", c.get_config()["leds"] == leds)

    c.set_config(orig, save=True)
    check("set_config save:true, Original wiederhergestellt", c.get_config() == orig)


def persist_prepare(c):
    """Markierung dauerhaft speichern; Original nur sichern, wenn noch keine Sicherung da ist."""
    orig = c.get_config()
    if not os.path.exists(BACKUP):
        with open(BACKUP, "w") as f:
            json.dump(orig, f)
    marked = copy.deepcopy(orig)
    marked["keys"][8] = MARKER
    c.set_config(marked, save=True)
    check("Markierung gespeichert", c.get_config() == marked)
    print("\nTaste 9 ist jetzt F13 (Markierung). Board ab- und wieder anstecken, dann:\n"
          "    python tools/check_protocol.py --persist-check")


def persist_check(c):
    got = c.get_config()
    check("Belegung nach Neustart erhalten", got["keys"][8] == MARKER, got["keys"][8])
    if os.path.exists(BACKUP):
        with open(BACKUP) as f:
            c.set_config(json.load(f), save=True)
        os.remove(BACKUP)
        print("Ursprüngliche Belegung wiederhergestellt.")


def watch_events(c, seconds):
    """Hand-Test: Tasten drücken, Ereignisse werden angezeigt."""
    print("Drücke Tasten am Board (%d s) …" % seconds)
    end = time.time() + seconds
    seen = 0
    while time.time() < end:
        ev = c.read_event(timeout=0.5)
        if ev:
            seen += 1
            print("  Taste %s %s" % (ev.get("key", "?") + 1 if isinstance(ev.get("key"), int) else "?",
                                     "gedrückt" if ev.get("down") else "losgelassen"))
    check("Ereignisse empfangen", seen > 0, "keine – Taste gedrückt?")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port")
    ap.add_argument("--events", nargs="?", const=15, type=int, metavar="SEKUNDEN",
                    help="Hand-Test: Tastenereignisse anzeigen")
    ap.add_argument("--persist", action="store_true", help="Schritt 1 der Persistenzprüfung")
    ap.add_argument("--persist-check", action="store_true", help="Schritt 2, nach Ab-/Anstecken")
    a = ap.parse_args()
    try:
        c = connect(a.port)
    except ConnectionLost as e:
        print("FEHLER  Port %s: %s" % (a.port, e))
        sys.exit(1)
    try:
        if a.events:
            watch_events(c, a.events)
        else:
            (persist_check if a.persist_check else persist_prepare if a.persist else run)(c)
    except (BoardError, ConnectionLost) as e:
        check("Ablauf", False, e)
    finally:
        c.close()
    print("\n%d Fehler" % len(failures))
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()

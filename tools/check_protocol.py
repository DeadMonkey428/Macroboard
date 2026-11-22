"""Prüft eine MacroBoard-Firmware gegen docs/protocol.md.

    python tools/check_protocol.py [--port COM14]
    python tools/check_protocol.py --persist-check   (nach Ab-/Anstecken)
"""
import argparse
import copy
import json
import os
import sys
import tempfile

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "app"))

from macroboard_app.client import BoardClient, BoardError, ConnectionLost, find_board  # noqa: E402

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
    check("hello", h.get("device") == "macroboard" and h.get("proto") == 1 and h.get("keys") == 9
          and isinstance(h.get("fw"), str), h)

    orig = c.get_config()
    check("get_config", len(orig.get("keys", [])) == 9 and isinstance(orig.get("leds"), dict), orig)
    with open(BACKUP, "w") as f:
        json.dump(orig, f)
    try:
        _checks(c, orig)
    except BaseException:
        # Abbruch mitten im Lauf: Test-Config nicht im RAM des Boards stehen lassen
        try:
            c.set_config(orig, save=False)
        except Exception:
            pass
        raise


def _checks(c, orig):
    test = copy.deepcopy(orig)
    test["keys"][8] = {"type": "combo", "codes": [224, 225, 16]}
    test["keys"][7] = {"type": "consumer", "code": 233}
    test["leds"] = dict(test["leds"], effect="static", brightness=40, press_color=None)
    c.set_config(test, save=False)
    check("set_config save:false + zurücklesen", c.get_config() == test, c.get_config())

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

    marked = copy.deepcopy(orig)
    marked["keys"][8] = MARKER
    c.set_config(marked, save=True)
    check("set_config save:true", c.get_config() == marked)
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


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port")
    ap.add_argument("--persist-check", action="store_true")
    a = ap.parse_args()
    c = connect(a.port)
    try:
        (persist_check if a.persist_check else run)(c)
    except (BoardError, ConnectionLost) as e:
        check("Ablauf", False, e)
    finally:
        c.close()
    print("\n%d Fehler" % len(failures))
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()

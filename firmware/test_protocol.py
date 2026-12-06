# Tests für protocol.py – laufen mit pytest und mit `python firmware/test_protocol.py`.
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from leds import FX  # noqa: E402
from protocol import (
    default_config, validate_keys, validate_leds, merge_config, pack, unpack,
)


def raises(fn, *args):
    try:
        fn(*args)
    except ValueError as e:
        assert str(e), "Fehlertext leer"
        return
    raise AssertionError("ValueError erwartet: %r" % (args,))


def keys_with(entry):
    keys = default_config()["keys"]
    keys[0] = entry
    return keys


def combo(codes):
    return validate_keys(keys_with({"type": "combo", "codes": codes}))


def test_default_valid():
    c = default_config()
    assert validate_keys(c["keys"]) == c["keys"]
    assert validate_leds(c["leds"]) == c["leds"]
    assert default_config() is not default_config()
    c["keys"][0] = {"type": "none"}
    c["leds"]["colors"][0][0] = 1
    assert default_config()["keys"][0] == {"type": "consumer", "code": 402}
    assert default_config()["leds"]["colors"][0] == [255, 255, 255]


def test_default_values():
    c = default_config()
    assert [k.get("code") for k in c["keys"]] == [402, None, 233, 234, 226, 181, 182, 205, None]
    assert c["keys"][1] == {"type": "none"} and c["keys"][8] == {"type": "none"}
    assert c["leds"] == {"effect": "rainbow", "brightness": 77, "speed": 5,
                         "colors": [[255, 255, 255]] * 9, "press_color": [255, 255, 255],
                         "press_effect": "glow", "press_dur": 4, "fx": {}}


def test_combo_rules():
    assert combo([224, 225, 16])[0] == {"type": "combo", "codes": [224, 225, 16]}
    for bad in ([], [4] * 9, [3], [232], [4, 4], [4, 5, 6, 7, 8, 9, 10], "4", [True], [4.0]):
        raises(combo, bad)
    assert combo([4, 5, 6, 7, 8, 9, 224, 225])[0]["codes"] == [4, 5, 6, 7, 8, 9, 224, 225]


def test_consumer_rules():
    def cons(code):
        return validate_keys(keys_with({"type": "consumer", "code": code}))
    assert cons(1)[0]["code"] == 1 and cons(1023)[0]["code"] == 1023
    for bad in (0, 1024, "233", True, None):
        raises(cons, bad)


def test_keys_count_and_type():
    raises(validate_keys, default_config()["keys"][:8])
    raises(validate_keys, keys_with({"type": "macro"}))
    raises(validate_keys, keys_with("none"))
    raises(validate_keys, {"0": {"type": "none"}})
    raises(validate_keys, None)


def test_unknown_fields_dropped():
    assert combo([4])[0] == {"type": "combo", "codes": [4]}
    out = validate_keys(keys_with({"type": "combo", "codes": [4], "label": "x"}))
    assert out[0] == {"type": "combo", "codes": [4]}
    out = validate_keys(keys_with({"type": "none", "x": 1}))
    assert out[0] == {"type": "none"}
    leds = default_config()["leds"]
    leds["extra"] = 1
    assert "extra" not in validate_leds(leds)
    merged = merge_config(default_config(), {"foo": 1})
    assert "foo" not in merged and merged == default_config()


def leds_with(**kw):
    leds = default_config()["leds"]
    leds.update(kw)
    return leds


def test_leds_rules():
    for bad in (dict(effect="blink"), dict(brightness=256), dict(brightness=-1),
                dict(speed=0), dict(speed=11), dict(colors=[[0, 0, 0]] * 8),
                dict(colors=[[256, 0, 0]] + [[0, 0, 0]] * 8),
                dict(colors=[[1, 2]] + [[0, 0, 0]] * 8),
                dict(press_color=[1, 2]), dict(press_color=[True, 0, 0]),
                dict(brightness=True), dict(press_effect="blink"), dict(press_dur=0),
                dict(press_dur=11), dict(press_dur=True)):
        raises(validate_leds, leds_with(**bad))
    raises(validate_leds, None)
    l = default_config()["leds"]
    del l["speed"]
    raises(validate_leds, l)
    assert validate_leds(leds_with(press_color=None))["press_color"] is None
    for eff in ("off", "static", "rainbow", "breathe", "wave", "spectrum", "comet", "plasma", "twinkle", "dim"):
        assert validate_leds(leds_with(effect=eff))["effect"] == eff
    for pe in ("glow", "fade", "ring", "cross", "flash", "off"):
        assert validate_leds(leds_with(press_effect=pe))["press_effect"] == pe


def test_fx_rules():
    ok = validate_leds(leds_with(fx={"wave": {"width": 9, "dir": 3}, "dim": {"level": 1}}))
    assert ok["fx"] == {"wave": {"width": 9, "dir": 3}, "dim": {"level": 1}}
    # Unbekanntes fällt weg (neuere App), fehlende Werte gelten als Standard
    assert validate_leds(leds_with(fx={"wave": {"x": 1}, "blink": {"a": 1}}))["fx"] == {}
    assert validate_leds(leds_with())["fx"] == {}
    for bad in ({"wave": {"dir": 4}}, {"comet": {"tail": 0}}, {"dim": {"level": True}}, {"wave": 3}, []):
        raises(validate_leds, leds_with(fx=bad))


def test_fx_kept_when_old_app_sends_leds_without_fx():
    cur = merge_config(default_config(), {"leds": leds_with(fx={"comet": {"tail": 6}})})
    old = default_config()["leds"]
    del old["fx"]
    assert merge_config(cur, {"leds": old})["leds"]["fx"] == {"comet": {"tail": 6}}


def old_leds(effect, pc):
    """Config von Firmware ≤ 0.8 / alter App: ohne press_effect/press_dur."""
    leds = default_config()["leds"]
    del leds["press_effect"], leds["press_dur"]
    leds.update(effect=effect, press_color=pc)
    return leds


def test_old_leds_are_migrated():
    pick = lambda l: (l["effect"], l["press_effect"], l["press_color"], l["press_dur"])
    assert pick(validate_leds(old_leds("rainbow", [1, 2, 3]))) == ("rainbow", "glow", [1, 2, 3], 4)
    assert pick(validate_leds(old_leds("rainbow", None))) == ("rainbow", "off", [255, 255, 255], 4)
    assert pick(validate_leds(old_leds("reactive", [1, 2, 3]))) == ("dim", "fade", [1, 2, 3], 4)
    assert pick(validate_leds(old_leds("reactive", None))) == ("dim", "fade", [255, 255, 255], 4)
    assert pick(validate_leds(old_leds("ripple", None))) == ("dim", "ring", None, 4)
    assert pick(validate_leds(old_leds("ripple", [0, 0, 9]))) == ("dim", "ring", [0, 0, 9], 4)
    # alte App schickt die press_effect-Felder aus get_config einfach mit zurück
    echoed = dict(old_leds("reactive", [1, 2, 3]), press_effect="glow", press_dur=7)
    assert pick(validate_leds(echoed)) == ("dim", "fade", [1, 2, 3], 7)


def test_merge_partial():
    cur = default_config()
    leds = leds_with(effect="static")
    m = merge_config(cur, {"leds": leds})
    assert m["leds"]["effect"] == "static" and m["keys"] == cur["keys"]
    keys = keys_with({"type": "none"})
    m = merge_config(cur, {"keys": keys})
    assert m["keys"][0] == {"type": "none"} and m["leds"] == cur["leds"]
    before = json.dumps(cur)
    raises(merge_config, cur, {"keys": [], "leds": leds})
    raises(merge_config, cur, "keys")
    assert json.dumps(cur) == before


def test_pack_roundtrip():
    c = merge_config(default_config(), {"leds": leds_with(effect="breathe", press_color=None)})
    data = pack(c)
    assert data[:3] == b"MB\x01"
    assert int.from_bytes(data[3:5], "big") == len(data) - 5
    assert unpack(data) == c
    assert unpack(data + b"\xff" * 100) == c


def test_unpack_garbage():
    good = pack(default_config())
    bad_cfg = json.dumps({"keys": [], "leds": {}}).encode()
    for data in (b"\xff" * 4096, b"", b"MB", b"MB\x01\x00\x05{bad", b"MB\x02" + good[3:],
                 b"MB\x01\x10\x00{}", b"MB\x01" + len(bad_cfg).to_bytes(2, "big") + bad_cfg,
                 b"MB\x01\x00\x02\xff\xfe"):
        assert unpack(data) == default_config(), data[:12]


def reply(line, config=None):
    from protocol import handle_line
    resp, new, save = handle_line(line, config or default_config())
    assert resp.endswith(b"\n") and resp.count(b"\n") == 1
    return json.loads(resp), new, save


def test_linebuffer_split():
    from protocol import LineBuffer
    lb = LineBuffer()
    assert lb.feed(b'{"a"') == []
    assert lb.feed(b':1}\n{"b":2}\r\n\n') == [b'{"a":1}', b'{"b":2}']
    assert lb.feed(b"") == []


def test_linebuffer_too_long():
    from protocol import LineBuffer, MAX_LINE
    lb = LineBuffer()
    assert lb.feed(b"x" * (MAX_LINE + 1)) == [LineBuffer.TOO_LONG]
    assert lb.feed(b"x" * 10) == []          # Rest der langen Zeile wird still verworfen
    assert lb.feed(b"yyy\n{}\n") == [b"{}"]
    lb2 = LineBuffer()
    assert lb2.feed(b"x" * MAX_LINE + b"\n") == [b"x" * MAX_LINE]


def test_hello():
    from protocol import HELLO
    r, new, _ = reply(b'{"cmd":"hello"}')
    assert r == dict(HELLO, time_ms=0, displays=[], update_mode=False, oled_slots=[], test_mode=False) and new is None
    assert (HELLO["proto"], HELLO["fw"]) == (11, "circuitpython-0.16")


def test_test_mode_switches_and_is_reported_in_hello():
    from protocol import Mode, handle_line
    mode = Mode()
    assert mode.test is False  # nach jedem Start aus
    resp, new, save = handle_line(b'{"cmd":"set_test_mode","on":true}', default_config(), 0, mode=mode)
    assert (json.loads(resp), new, save, mode.test) == ({"ok": True, "test_mode": True}, None, False, True)
    assert json.loads(handle_line(b'{"cmd":"hello"}', default_config(), 0, mode=mode)[0])["test_mode"] is True
    handle_line(b'{"cmd":"set_test_mode","on":false}', default_config(), 0, mode=mode)
    assert mode.test is False


def test_test_mode_rejects_bad_input():
    from protocol import Mode, handle_line
    mode = Mode()
    for line in (b'{"cmd":"set_test_mode","on":1}', b'{"cmd":"set_test_mode"}'):
        r = json.loads(handle_line(line, default_config(), 0, mode=mode)[0])
        assert r["ok"] is False and mode.test is False
    # Aufrufer ohne Mode-Objekt (z. B. Testwerkzeug): Fehler statt Absturz
    assert json.loads(handle_line(b'{"cmd":"set_test_mode","on":true}', default_config())[0])["ok"] is False


def test_set_sleep_in_ram_only():
    from protocol import Mode, handle_line
    mode = Mode()
    assert mode.sleep is False  # nach jedem Start wach
    resp, new, save = handle_line(b'{"cmd":"set_sleep","on":true}', default_config(), 0, mode=mode)
    assert (json.loads(resp), new, save, mode.sleep) == ({"ok": True}, None, False, True)
    handle_line(b'{"cmd":"set_sleep","on":false}', default_config(), 0, mode=mode)
    assert mode.sleep is False
    for line in (b'{"cmd":"set_sleep","on":1}', b'{"cmd":"set_sleep"}'):
        assert json.loads(handle_line(line, default_config(), 0, mode=mode)[0])["ok"] is False
    assert json.loads(handle_line(b'{"cmd":"set_sleep","on":true}', default_config())[0])["ok"] is False


def test_set_status_stores_colors_in_ram_only():
    from protocol import Mode, handle_line
    mode = Mode()
    assert mode.status == [None] * 9
    colors = [None] * 9
    colors[3] = [255, 0, 0]
    resp, new, save = handle_line(json.dumps({"cmd": "set_status", "colors": colors}).encode(), default_config(), 0, mode=mode)
    assert (json.loads(resp), new, save) == ({"ok": True}, None, False)
    assert mode.status[3] == [255, 0, 0] and mode.status[0] is None


def test_set_status_rejects_bad_input():
    from protocol import Mode, handle_line
    mode = Mode()
    for colors in ([None] * 8, [[256, 0, 0]] + [None] * 8, [[1, 2]] + [None] * 8, "rot", None):
        line = json.dumps({"cmd": "set_status", "colors": colors}).encode()
        assert json.loads(handle_line(line, default_config(), 0, mode=mode)[0])["ok"] is False
        assert mode.status == [None] * 9
    line = json.dumps({"cmd": "set_status", "colors": [None] * 9}).encode()
    assert json.loads(handle_line(line, default_config())[0])["ok"] is False  # ohne Mode-Objekt


def test_get_config():
    cfg = default_config()
    r, new, _ = reply(b'{"cmd":"get_config"}', cfg)
    assert r == {"ok": True, "config": cfg} and new is None


def test_set_config_ok():
    cfg = default_config()
    cfg["keys"][0] = {"type": "combo", "codes": [224, 4]}
    line = json.dumps({"cmd": "set_config", "config": cfg}).encode()
    r, new, save = reply(line)
    assert r == {"ok": True} and new == cfg and save is True
    line = json.dumps({"cmd": "set_config", "config": cfg, "save": False}).encode()
    assert reply(line)[2] is False
    leds = default_config()["leds"]
    leds["effect"] = "off"
    r, new, _ = reply(json.dumps({"cmd": "set_config", "config": {"leds": leds}}).encode(), cfg)
    assert new["keys"] == cfg["keys"] and new["leds"]["effect"] == "off"


def test_errors():
    for line in (b"{bad", b"[]", b'"hello"', b'{"cmd":"nope"}', b'{"cmd":"set_config"}',
                 b'{"cmd":"set_config","config":{"keys":[]}}',
                 b'{"cmd":"set_config","config":{},"save":"ja"}', b"\xff"):
        r, new, _ = reply(line)
        assert r["ok"] is False and r["error"] and new is None, line


def test_error_response():
    from protocol import error_response
    assert json.loads(error_response("line too long")) == {"ok": False, "error": "line too long"}


def test_hello_time_ms():
    from protocol import handle_line
    r = json.loads(handle_line(b'{"cmd":"hello"}', default_config(), 12345)[0])
    assert r["time_ms"] == 12345
    assert json.loads(handle_line(b'{"cmd":"hello"}', default_config())[0])["time_ms"] == 0


def test_host_type():
    assert validate_keys(keys_with({"type": "host", "x": 1}))[0] == {"type": "host"}


class FakeIcons:
    def __init__(self, displays=(0, 1, 2, 3, 4), update_mode=False, slots=(0, 1, 2, 3, 4, 5)):
        self.displays = list(displays)
        self.slots = list(slots)
        self.update_mode = update_mode
        self.reload_pending = False
        self.shown, self.saved, self.cleared, self.set = [], [], [], []

    def set_slots(self, slots):
        self.set.append(slots)

    def show(self, key, data):
        self.shown.append((key, data))

    def save(self, key, data):
        if self.update_mode:
            return False
        self.saved.append((key, data))
        return True

    def clear(self, key):
        self.cleared.append(key)

    def restore(self, key):
        self.shown.append((key, "gespeichert"))


def b64(data):
    import binascii
    return binascii.b2a_base64(data).decode().strip()


ICON = bytes(range(256)) + bytes(104)


def icon_cmd(icons, msg):
    from protocol import handle_line
    resp, new, _ = handle_line(json.dumps(msg).encode(), default_config(), 0, icons)
    assert new is None
    return json.loads(resp)


def test_hello_reports_displays_slots_and_update_mode():
    from protocol import handle_line
    r = json.loads(handle_line(b'{"cmd":"hello"}', default_config(), 7, FakeIcons((0, 8), True, (0, 1, 8)))[0])
    assert (r["proto"], r["displays"], r["oled_slots"], r["update_mode"]) == (11, [0, 8], [0, 1, 8], True)
    r = json.loads(handle_line(b'{"cmd":"hello"}', default_config())[0])  # ohne Displays
    assert (r["displays"], r["oled_slots"], r["update_mode"]) == ([], [], False)


def test_set_icon_shows_and_saves():
    ic = FakeIcons()
    assert icon_cmd(ic, {"cmd": "set_icon", "key": 2, "data": b64(ICON)}) == {"ok": True}
    assert ic.shown == [(2, ICON)] and ic.saved == [(2, ICON)]


def test_set_icon_in_update_mode_shows_but_reports():
    ic = FakeIcons(update_mode=True)
    assert icon_cmd(ic, {"cmd": "set_icon", "key": 2, "data": b64(ICON)}) == {"ok": False, "error": "update_mode"}
    assert ic.shown == [(2, ICON)] and ic.saved == []


def test_set_icon_errors():
    ic = FakeIcons()
    for msg in ({"cmd": "set_icon", "key": 6, "data": b64(ICON)},          # Taste ohne Display
                {"cmd": "set_icon", "key": 9, "data": b64(ICON)},
                {"cmd": "set_icon", "key": "1", "data": b64(ICON)},
                {"cmd": "set_icon", "key": 1, "data": b64(ICON[:359])},    # falsche Länge
                {"cmd": "set_icon", "key": 1, "data": "!!kein base64!!"},
                {"cmd": "set_icon", "key": 1}):
        r = icon_cmd(ic, msg)
        assert r["ok"] is False and r["error"], msg
    assert ic.shown == [] and ic.saved == []
    assert icon_cmd(None, {"cmd": "set_icon", "key": 1, "data": b64(ICON)})["ok"] is False  # Board ohne Displays


def test_clear_icon():
    ic = FakeIcons()
    assert icon_cmd(ic, {"cmd": "clear_icon", "key": 4}) == {"ok": True}
    assert ic.cleared == [4]
    assert icon_cmd(ic, {"cmd": "clear_icon", "key": 7})["ok"] is False


def test_set_oled_slots():
    ic = FakeIcons()
    assert icon_cmd(ic, {"cmd": "set_oled_slots", "slots": [0, 8, 4]}) == {"ok": True}
    assert ic.set == [[0, 4, 8]] and ic.reload_pending is True
    ic = FakeIcons()
    assert icon_cmd(ic, {"cmd": "set_oled_slots", "slots": []}) == {"ok": True}
    assert ic.set == [[]]


def test_set_oled_slots_errors():
    ic = FakeIcons()
    for slots in ([9], [-1], [1, 1], ["1"], [True], [1.0], "1,2", None, {"0": 1}):
        r = icon_cmd(ic, {"cmd": "set_oled_slots", "slots": slots})
        assert r["ok"] is False and r["error"], slots
    assert icon_cmd(ic, {"cmd": "set_oled_slots"})["ok"] is False
    assert ic.set == [] and ic.reload_pending is False
    ic = FakeIcons(update_mode=True)
    assert icon_cmd(ic, {"cmd": "set_oled_slots", "slots": [0]}) == {"ok": False, "error": "update_mode"}
    assert ic.set == [] and ic.reload_pending is False
    assert icon_cmd(None, {"cmd": "set_oled_slots", "slots": [0]})["ok"] is False


class FakeFiles:
    def __init__(self, fail=None):
        self.fail = fail
        self.reload_pending = False
        self.writes, self.commits = [], []

    def write(self, path, offset, data):
        if self.fail:
            raise ValueError(self.fail)
        self.writes.append((path, offset, data))
        return offset + len(data)

    def commit(self, files):
        if self.fail:
            raise ValueError(self.fail)
        self.commits.append(files)


def file_cmd(files, msg):
    from protocol import handle_line
    resp, new, _ = handle_line(json.dumps(msg).encode(), default_config(), 0, FakeIcons(), files)
    assert new is None
    return json.loads(resp)


def test_write_file():
    f = FakeFiles()
    assert file_cmd(f, {"cmd": "write_file", "path": "main.py", "offset": 10, "data": b64(b"abc")}) == {"ok": True, "size": 13}
    assert f.writes == [("main.py", 10, b"abc")] and f.reload_pending is False
    for msg in ({"cmd": "write_file", "path": "main.py", "offset": 0, "data": "!!kein base64!!"},
                {"cmd": "write_file", "path": "main.py", "offset": 0}):
        r = file_cmd(f, msg)
        assert r["ok"] is False and r["error"], msg
    assert len(f.writes) == 1
    r = file_cmd(FakeFiles("Pfad nicht erlaubt"), {"cmd": "write_file", "path": "x", "offset": 0, "data": ""})
    assert r == {"ok": False, "error": "Pfad nicht erlaubt"}
    r = file_cmd(None, {"cmd": "write_file", "path": "main.py", "offset": 0, "data": ""})
    assert r["ok"] is False and r["error"]


def test_commit_files():
    f = FakeFiles()
    files = [{"path": "main.py", "size": 3, "crc32": 1}]
    assert file_cmd(f, {"cmd": "commit_files", "files": files}) == {"ok": True}
    assert f.commits == [files] and f.reload_pending is True
    f = FakeFiles("update_mode")
    assert file_cmd(f, {"cmd": "commit_files", "files": files}) == {"ok": False, "error": "update_mode"}
    assert f.reload_pending is False
    assert file_cmd(None, {"cmd": "commit_files", "files": files})["ok"] is False


def test_key_event():
    from protocol import key_event
    line = key_event(3, True)
    assert line.endswith(b"\n") and line.count(b"\n") == 1
    assert json.loads(line) == {"event": "key", "key": 3, "down": True}
    assert json.loads(key_event(8, False)) == {"event": "key", "key": 8, "down": False}


# --- v8: Gesten, Ebene 2, Profil, Kurzdruck ---

NONE = {"type": "none"}
C8 = {"type": "combo", "codes": [224, 225, 226, 227, 228, 229, 230, 231]}


def test_gestures_and_layer_entries_validate():
    keys = validate_keys(keys_with({"type": "combo", "codes": [4], "hold": {"type": "host"},
                                    "double": {"type": "consumer", "code": 233}, "x": 1}))
    assert keys[0] == {"type": "combo", "codes": [4], "hold": {"type": "host"}, "double": {"type": "consumer", "code": 233}}
    assert validate_keys(keys_with({"type": "layer"}))[0] == {"type": "layer"}
    assert validate_keys(keys_with({"type": "host", "hold": {"type": "layer"}}))[0]["hold"] == {"type": "layer"}
    # leere Gesten fallen weg – sonst wartete die Taste grundlos
    assert validate_keys(keys_with({"type": "host", "hold": NONE, "double": NONE}))[0] == {"type": "host"}


def test_plain_entry_unchanged_byte_for_byte():
    assert validate_keys(keys_with({"type": "consumer", "code": 233}))[0] == {"type": "consumer", "code": 233}


def test_gesture_rules():
    # Gesten in Gesten gibt es nicht – fällt wie jedes unbekannte Feld weg
    assert validate_keys(keys_with({"type": "host", "hold": {"type": "host", "hold": {"type": "host"}}}))[0]["hold"] == {"type": "host"}
    raises(validate_keys, keys_with({"type": "host", "hold": "x"}))
    raises(validate_keys, keys_with({"type": "host", "double": {"type": "combo", "codes": []}}))


def test_layer_array():
    from protocol import validate_layer
    layer = [NONE] * 9
    layer[2] = {"type": "combo", "codes": [5], "hold": {"type": "host"}}
    assert validate_layer(layer)[2] == layer[2]
    raises(validate_layer, [NONE] * 8)
    raises(validate_layer, [{"type": "layer"}] + [NONE] * 8)  # Ebenen-Taste nur auf Ebene 1
    raises(validate_layer, [{"type": "host", "hold": {"type": "layer"}}] + [NONE] * 8)


def test_config_always_has_layer():
    assert default_config()["layer"] == [NONE] * 9
    cur = default_config()
    layer = [NONE] * 9
    layer[1] = {"type": "host"}
    m = merge_config(cur, {"layer": layer})
    assert m["layer"][1] == {"type": "host"} and m["keys"] == cur["keys"]
    assert merge_config(m, {"keys": cur["keys"]})["layer"] == m["layer"]  # alte App ohne layer: bleibt
    old = {"keys": cur["keys"], "leds": cur["leds"]}  # gespeichert von Firmware ≤ 0.10
    assert unpack(pack(old))["layer"] == [NONE] * 9


def test_worst_case_config_fits_storage():
    from protocol import NVM_BYTES
    full = dict(C8, hold=dict(C8), double=dict(C8))
    cfg = default_config()
    cfg["keys"] = [full] * 9
    cfg["layer"] = [full] * 9
    cfg["leds"]["fx"] = {e: {p: hi for p, (_lo, hi, _d) in ps.items()} for e, ps in FX.items()}
    m = merge_config(default_config(), cfg)
    assert len(pack(m)) <= NVM_BYTES
    assert unpack(pack(m)) == m


def test_longest_pattern_fits_storage_and_line():
    from protocol import NVM_BYTES, MAX_LINE, PATTERN_STEPS
    cfg = default_config()
    cfg["leds"].update(effect="custom", pattern=[{"seconds": 59.95, "colors": "ffffff" * 9}] * PATTERN_STEPS,
                       pattern_name="x" * 24, pattern_speed=2.55, pattern_mode="pingpong",
                       pattern_transition="fade", pattern_gradient=True)
    m = merge_config(default_config(), cfg)
    assert len(pack(m)) <= NVM_BYTES - 1000  # neben der Standardbelegung bleibt Platz für eigene Tasten
    assert len(json.dumps({"cmd": "set_config", "config": m}, separators=(",", ":"))) < MAX_LINE
    assert unpack(pack(m)) == m


def test_pattern_compact_and_old_lists_converted():
    leds = default_config()["leds"]
    assert not any(k.startswith("pattern") for k in validate_leds(leds))  # ohne Muster: nichts gespeichert
    old = dict(leds, pattern=[{"seconds": 1, "color": [255, 0, 16]},
                              {"seconds": 0.5, "colors": [[1, 2, 3]] * 9}])  # so speicherte Firmware 0.15
    assert validate_leds(old)["pattern"] == [{"seconds": 1, "colors": "ff0010" * 9},
                                            {"seconds": 0.5, "colors": "010203" * 9}]
    assert validate_leds(dict(leds, pattern=[{"seconds": 1, "colors": "ABCDEF" * 9}]))["pattern"][0]["colors"] == "abcdef" * 9
    for bad in ("ff" * 26, "gg0000" * 9, " f0000" + "ff0000" * 8, "-f0000" + "ff0000" * 8, [[1, 2, 3]] * 8):
        raises(validate_leds, dict(leds, pattern=[{"seconds": 1, "colors": bad}]))
    raises(validate_leds, dict(leds, pattern=[]))
    raises(validate_leds, dict(leds, pattern=[{"seconds": 1, "colors": "000000" * 9}] * 25))
    raises(validate_leds, dict(leds, pattern=[{"seconds": 61, "colors": "000000" * 9}]))


def test_saved_015_config_survives_update():
    # So lag eine Config von Firmware 0.15 im Speicher: Muster als Listen, alle Muster-Felder gesetzt
    cfg = default_config()
    cfg["keys"][1] = {"type": "combo", "codes": [224, 4], "hold": {"type": "host"}}
    cfg["leds"].update(effect="custom", pattern=[{"seconds": 1, "color": [255, 0, 0]}, {"seconds": 0.5, "colors": [[0, 0, 255]] * 9}],
                       pattern_name="Mein", pattern_speed=1, pattern_mode="loop", pattern_transition="fade", pattern_gradient=False)
    m = unpack(_MAGIC_015 + len(json.dumps(cfg).encode()).to_bytes(2, "big") + json.dumps(cfg).encode())
    assert m["keys"] == cfg["keys"]  # Belegung bleibt – kein stilles Zurücksetzen auf Standard
    assert m["leds"]["effect"] == "custom" and m["leds"]["pattern"][1] == {"seconds": 0.5, "colors": "0000ff" * 9}


_MAGIC_015 = b"MB"


def test_set_config_rejects_config_too_big_for_storage():
    from protocol import handle_line
    import protocol
    old = protocol.NVM_BYTES
    protocol.NVM_BYTES = 600
    try:
        cfg = default_config()
        cfg["layer"] = [dict(C8)] * 9
        r = json.loads(handle_line(json.dumps({"cmd": "set_config", "config": cfg}).encode(), default_config())[0])
        assert r["ok"] is False
    finally:
        protocol.NVM_BYTES = old


def test_long_lines_up_to_4096():
    from protocol import LineBuffer, MAX_LINE
    assert MAX_LINE == 4096
    assert LineBuffer().feed(b"x" * 4000 + b"\n") == [b"x" * 4000]


def test_set_profile_ram_only_and_clear():
    from protocol import Mode, handle_line
    mode = Mode()
    assert mode.profile is None
    keys = [NONE] * 9
    keys[0] = {"type": "combo", "codes": [4], "hold": {"type": "host"}}
    layer = [NONE] * 9
    cfg = default_config()
    resp, new, save = handle_line(json.dumps({"cmd": "set_profile", "keys": keys, "layer": layer}).encode(), cfg, 0, mode=mode)
    assert (json.loads(resp), new, save) == ({"ok": True}, None, False)
    assert mode.profile == {"keys": keys, "layer": layer}
    assert json.loads(handle_line(b'{"cmd":"get_config"}', cfg, 0, mode=mode)[0])["config"] == cfg  # nie das Profil
    handle_line(b'{"cmd":"set_profile","keys":null}', cfg, 0, mode=mode)
    assert mode.profile is None


def test_set_profile_rejects_bad_input():
    from protocol import Mode, handle_line
    mode = Mode()
    for msg in ({"keys": [NONE] * 8, "layer": [NONE] * 9}, {"keys": [NONE] * 9}, {"keys": [NONE] * 9, "layer": [{"type": "layer"}] + [NONE] * 8}):
        msg["cmd"] = "set_profile"
        assert json.loads(handle_line(json.dumps(msg).encode(), default_config(), 0, mode=mode)[0])["ok"] is False
        assert mode.profile is None
    assert json.loads(handle_line(b'{"cmd":"set_profile","keys":null}', default_config())[0])["ok"] is False


def test_tap_queues_keys_for_main():
    from protocol import Mode, handle_line
    mode = Mode()
    r, _, _ = handle_line(b'{"cmd":"tap","codes":[224,4]}', default_config(), 0, mode=mode)
    assert json.loads(r) == {"ok": True}
    handle_line(b'{"cmd":"tap","cc":233}', default_config(), 0, mode=mode)
    assert mode.taps == [([224, 4], None), ([], 233)]
    for line in (b'{"cmd":"tap","codes":[3]}', b'{"cmd":"tap"}', b'{"cmd":"tap","cc":0}', b'{"cmd":"tap","codes":[]}'):
        assert json.loads(handle_line(line, default_config(), 0, mode=mode)[0])["ok"] is False
    assert len(mode.taps) == 2


def test_fire_event():
    from protocol import fire_event
    assert json.loads(fire_event("L3.hold", "host")) == {"event": "fire", "id": "L3.hold", "type": "host"}


def test_show_icon_is_ram_only_and_marks_live():
    from protocol import Mode, handle_line
    import base64
    icons, mode = FakeIcons(), Mode()
    data = base64.b64encode(bytes(360)).decode()
    r = json.loads(handle_line(json.dumps({"cmd": "show_icon", "key": 1, "data": data}).encode(), default_config(), 0, icons, None, mode)[0])
    assert r == {"ok": True} and icons.shown == [(1, bytes(360))] and icons.saved == []
    assert mode.live == {1}
    handle_line(b'{"cmd":"show_icon","key":1,"data":null}', default_config(), 0, icons, None, mode)
    assert icons.shown[-1] == (1, "gespeichert") and mode.live == set()


def test_show_icon_errors():
    from protocol import Mode, handle_line
    icons, mode = FakeIcons(), Mode()
    for msg in ({"key": 7, "data": None}, {"key": 1, "data": "AAAA"}, {"key": 1}):
        msg["cmd"] = "show_icon"
        assert json.loads(handle_line(json.dumps(msg).encode(), default_config(), 0, icons, None, mode)[0])["ok"] is False
    assert mode.live == set() and icons.shown == []

def test_layer_key_tap_has_no_gestures():
    # sonst wäre Ebene 2 nur 0 ms aktiv (verzögertes Tippen) – Gesten fallen weg
    assert validate_keys(keys_with({"type": "layer", "hold": {"type": "host"}, "double": {"type": "host"}}))[0] == {"type": "layer"}


if __name__ == "__main__":
    for name, fn in sorted(globals().items()):
        if name.startswith("test_"):
            fn()
            print("ok", name)

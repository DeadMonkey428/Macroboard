# Tests für protocol.py – laufen mit pytest und mit `python firmware/test_protocol.py`.
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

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
                         "colors": [[255, 255, 255]] * 9, "press_color": [255, 255, 255]}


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
                dict(brightness=True)):
        raises(validate_leds, leds_with(**bad))
    raises(validate_leds, None)
    l = default_config()["leds"]
    del l["speed"]
    raises(validate_leds, l)
    assert validate_leds(leds_with(press_color=None))["press_color"] is None
    for eff in ("off", "static", "rainbow", "breathe", "wave", "spectrum", "comet", "plasma",
                "twinkle", "reactive", "ripple"):
        assert validate_leds(leds_with(effect=eff))["effect"] == eff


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
    assert r == dict(HELLO, time_ms=0) and new is None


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


def test_hello_v2():
    from protocol import handle_line
    r = json.loads(handle_line(b'{"cmd":"hello"}', default_config(), 12345)[0])
    assert r["proto"] == 2 and r["fw"] == "circuitpython-0.3" and r["time_ms"] == 12345
    assert json.loads(handle_line(b'{"cmd":"hello"}', default_config())[0])["time_ms"] == 0


def test_host_type():
    assert validate_keys(keys_with({"type": "host", "x": 1}))[0] == {"type": "host"}


def test_key_event():
    from protocol import key_event
    line = key_event(3, True)
    assert line.endswith(b"\n") and line.count(b"\n") == 1
    assert json.loads(line) == {"event": "key", "key": 3, "down": True}
    assert json.loads(key_event(8, False)) == {"event": "key", "key": 8, "down": False}


if __name__ == "__main__":
    for name, fn in sorted(globals().items()):
        if name.startswith("test_"):
            fn()
            print("ok", name)

# Tests für engine.py – laufen mit pytest und mit `python firmware/test_engine.py`.
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from engine import KeyEngine

NONE = {"type": "none"}


def engine(*entries):
    keys = list(entries) + [NONE] * (9 - len(entries))
    e = KeyEngine()
    e.set_keys(keys)
    return e


def test_combo():
    e = engine({"type": "combo", "codes": [224, 225, 16]})
    assert e.down(0) == ([224, 225, 16], None)
    assert e.up(0) == ([224, 225, 16], None)


def test_consumer():
    e = engine({"type": "consumer", "code": 233})
    assert e.down(0) == ([], 233)
    assert e.up(0) == ([], 233)


def test_none():
    e = engine()
    assert e.down(4) == ([], None)
    assert e.up(4) == ([], None)


def test_shared_modifier():
    e = engine({"type": "combo", "codes": [224, 4]}, {"type": "combo", "codes": [224, 5]})
    assert e.down(0) == ([224, 4], None)
    assert e.down(1) == ([5], None)
    assert e.up(0) == ([4], None)
    assert e.up(1) == ([224, 5], None)


def test_shared_consumer():
    e = engine({"type": "consumer", "code": 233}, {"type": "consumer", "code": 233})
    assert e.down(0) == ([], 233)
    assert e.down(1) == ([], None)
    assert e.up(0) == ([], None)
    assert e.up(1) == ([], 233)


def test_config_change_while_held():
    e = engine({"type": "combo", "codes": [224, 4]})
    e.down(0)
    e.set_keys([{"type": "consumer", "code": 233}] + [NONE] * 8)
    assert e.up(0) == ([224, 4], None)
    assert e.down(0) == ([], 233)


def test_up_without_down():
    e = engine({"type": "combo", "codes": [4]})
    assert e.up(0) == ([], None)
    e.down(0)
    e.up(0)
    assert e.up(0) == ([], None)


def test_volume_repeats_while_held():
    e = engine({"type": "consumer", "code": 233})
    e.down(0, 1000)
    assert e.repeats(1499) == []           # erst nach 500 ms
    assert e.repeats(1500) == [233]
    assert e.repeats(1550) == []           # dann alle 100 ms
    assert e.repeats(1600) == [233]
    e.up(0)
    assert e.repeats(5000) == []


def test_only_volume_repeats():
    e = engine({"type": "consumer", "code": 226}, {"type": "consumer", "code": 205},
               {"type": "combo", "codes": [224, 4]}, {"type": "consumer", "code": 234})
    for i in range(4):
        e.down(i, 0)
    assert e.repeats(600) == [234]          # Stumm, Play/Pause, Kombinationen nicht


def test_host_presses_nothing():
    e = engine({"type": "host"})
    assert e.down(0, 0) == ([], None)
    assert e.repeats(5000) == []
    assert e.up(0) == ([], None)


if __name__ == "__main__":
    for name, fn in sorted(globals().items()):
        if name.startswith("test_"):
            fn()
            print("ok", name)

# Tests für engine.py – laufen mit pytest und mit `python firmware/test_engine.py`.
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from engine import DOUBLE_MS, HOLD_MS, KeyEngine

NONE = {"type": "none"}
A = {"type": "combo", "codes": [224, 4]}
B = {"type": "combo", "codes": [5]}
VOL = {"type": "consumer", "code": 233}
FN = {"type": "layer"}


def engine(*entries, layer=None):
    keys = list(entries) + [NONE] * (9 - len(entries))
    e = KeyEngine()
    e.set_keys(keys, layer)
    return e


def hid(ops):
    """Nur das, was am PC ankommt: (press|release, codes, cc)."""
    return [o for o in ops if o[0] != "fire"]


def fired(ops):
    return [(o[1], o[2]) for o in ops if o[0] == "fire"]


def test_combo():
    e = engine({"type": "combo", "codes": [224, 225, 16]})
    assert e.down(0, 0) == [("fire", "0", "combo"), ("press", [224, 225, 16], None)]
    assert e.up(0, 10) == [("release", [224, 225, 16], None)]


def test_consumer():
    e = engine(VOL)
    assert hid(e.down(0, 0)) == [("press", [], 233)]
    assert hid(e.up(0, 1)) == [("release", [], 233)]


def test_none_fires_nothing():
    e = engine()
    assert e.down(4, 0) == []
    assert e.up(4, 1) == []


def test_host_only_fires():
    e = engine({"type": "host"})
    assert e.down(0, 0) == [("fire", "0", "host")]
    assert e.repeats(5000) == []
    assert e.up(0, 1) == []


def test_shared_modifier():
    e = engine({"type": "combo", "codes": [224, 4]}, {"type": "combo", "codes": [224, 5]})
    assert hid(e.down(0, 0)) == [("press", [224, 4], None)]
    assert hid(e.down(1, 0)) == [("press", [5], None)]
    assert hid(e.up(0, 0)) == [("release", [4], None)]
    assert hid(e.up(1, 0)) == [("release", [224, 5], None)]


def test_shared_consumer():
    e = engine(VOL, VOL)
    assert hid(e.down(0, 0)) == [("press", [], 233)]
    assert hid(e.down(1, 0)) == []
    assert hid(e.up(0, 0)) == []
    assert hid(e.up(1, 0)) == [("release", [], 233)]


def test_config_change_while_held():
    e = engine({"type": "combo", "codes": [224, 4]})
    e.down(0, 0)
    e.set_keys([VOL] + [NONE] * 8)
    assert hid(e.up(0, 0)) == [("release", [224, 4], None)]
    assert hid(e.down(0, 0)) == [("press", [], 233)]


def test_up_without_down():
    e = engine(B)
    assert e.up(0, 0) == []
    e.down(0, 0)
    e.up(0, 0)
    assert e.up(0, 0) == []


def test_volume_repeats_while_held():
    e = engine(VOL)
    e.down(0, 1000)
    assert e.repeats(1499) == []           # erst nach 500 ms
    assert e.repeats(1500) == [233]
    assert e.repeats(1550) == []           # dann alle 100 ms
    assert e.repeats(1600) == [233]
    e.up(0, 1700)
    assert e.repeats(5000) == []


def test_only_volume_repeats():
    e = engine({"type": "consumer", "code": 226}, {"type": "consumer", "code": 205},
               {"type": "combo", "codes": [224, 4]}, {"type": "consumer", "code": 234})
    for i in range(4):
        e.down(i, 0)
    assert e.repeats(600) == [234]          # Stumm, Play/Pause, Kombinationen nicht


# --- Halten / Doppelt ---

def test_hold_key_tapped_short_sends_tap_on_release():
    e = engine(dict(A, hold=B))
    assert e.down(0, 0) == []               # noch offen: Tippen oder Halten?
    assert e.tick(HOLD_MS - 1) == []
    assert e.up(0, 100) == [("fire", "0", "combo"), ("press", [224, 4], None), ("release", [224, 4], None)]
    assert e.tick(5000) == []


def test_hold_key_held_sends_hold_until_release():
    e = engine(dict(A, hold=B))
    e.down(0, 0)
    assert e.tick(HOLD_MS) == [("fire", "0.hold", "combo"), ("press", [5], None)]
    assert e.tick(HOLD_MS + 10) == []
    assert e.up(0, 900) == [("release", [5], None)]


def test_double_tap():
    e = engine(dict(A, double=B))
    assert e.down(0, 0) == []
    assert e.up(0, 50) == []                # wartet auf den zweiten Druck
    assert e.tick(50 + DOUBLE_MS - 1) == []
    assert e.down(0, 200) == [("fire", "0.double", "combo"), ("press", [5], None)]
    assert e.up(0, 260) == [("release", [5], None)]
    assert e.tick(5000) == []               # kein nachträgliches Tippen


def test_single_tap_of_double_key_after_window():
    e = engine(dict(A, double=B))
    e.down(0, 0)
    e.up(0, 50)
    assert e.tick(50 + DOUBLE_MS) == [("fire", "0", "combo"), ("press", [224, 4], None), ("release", [224, 4], None)]
    assert e.tick(5000) == []


def test_hold_and_double_together():
    e = engine(dict(A, hold=B, double=VOL))
    e.down(0, 0)
    e.up(0, 100)                            # kurz → wartet auf Doppelt
    assert fired(e.down(0, 200)) == [("0.double", "consumer")]
    e.up(0, 300)
    e.down(0, 1000)
    assert fired(e.tick(1000 + HOLD_MS)) == [("0.hold", "combo")]


def test_host_gestures_fire_their_slot():
    e = engine(dict(NONE, type="host", hold={"type": "host"}))
    e.down(0, 0)
    assert e.tick(HOLD_MS) == [("fire", "0.hold", "host")]
    assert e.up(0, 600) == []


def test_plain_key_unaffected_by_other_pending_key():
    e = engine(dict(A, hold=B), VOL)
    e.down(0, 0)
    assert hid(e.down(1, 10)) == [("press", [], 233)]  # ohne Gesten: sofort


def test_keymap_swap_during_pending_gesture_uses_old_entry():
    e = engine(dict(A, hold=B))
    e.down(0, 0)
    e.set_keys([VOL] + [NONE] * 8)
    assert hid(e.tick(HOLD_MS)) == [("press", [5], None)]
    assert hid(e.up(0, 600)) == [("release", [5], None)]
    assert hid(e.down(0, 700)) == [("press", [], 233)]


# --- Ebene 2 ---

def test_layer_key_switches_while_held():
    e = engine(FN, A, B, layer=[NONE, VOL, NONE] + [NONE] * 6)
    assert e.down(0, 0) == [("fire", "0", "layer")]
    assert e.down(1, 10) == [("fire", "L1", "consumer"), ("press", [], 233)]
    e.up(1, 20)
    assert fired(e.down(2, 30)) == [("2", "combo")]  # leer auf Ebene 2 → Ebene 1
    e.up(2, 40)
    e.up(0, 50)
    assert fired(e.down(1, 60)) == [("1", "combo")]


def test_layer_on_hold_with_tap():
    e = engine(dict(VOL, hold=FN), A, layer=[NONE, B] + [NONE] * 7)
    e.down(0, 0)
    e.tick(HOLD_MS)                         # jetzt Ebene 2
    assert fired(e.down(1, 500)) == [("L1", "combo")]
    e.up(1, 510)
    e.up(0, 520)
    assert fired(e.down(1, 600)) == [("1", "combo")]


def test_key_held_across_layer_release_releases_its_own_codes():
    e = engine(FN, A, layer=[NONE, B] + [NONE] * 7)
    e.down(0, 0)
    e.down(1, 10)                           # B auf Ebene 2
    e.up(0, 20)                             # Fn los, Taste noch gehalten
    assert hid(e.up(1, 30)) == [("release", [5], None)]


def test_layer_released_after_keymap_swap():
    e = engine(FN, A, layer=[NONE, B] + [NONE] * 7)
    e.down(0, 0)
    e.set_keys([NONE] * 9)                  # Profilwechsel, während Fn gehalten
    e.up(0, 10)
    e.set_keys([FN, A] + [NONE] * 7, [NONE, B] + [NONE] * 7)
    assert fired(e.down(1, 20)) == [("1", "combo")]  # Ebene 2 nicht hängen geblieben


def test_reset_forgets_everything():
    e = engine(A, dict(B, hold=VOL), FN)
    e.down(0, 0)
    e.down(1, 0)
    e.down(2, 0)
    e.reset()
    assert e.up(0, 10) == [] and e.tick(5000) == [] and e.up(2, 10) == []


def test_layer2_key_with_only_gestures_is_not_skipped():
    e = engine(FN, A, layer=[NONE, dict(NONE, hold=B)] + [NONE] * 7)
    e.down(0, 0)
    e.down(1, 10)
    assert fired(e.tick(10 + HOLD_MS)) == [("L1.hold", "combo")]


if __name__ == "__main__":
    for name, fn in sorted(globals().items()):
        if name.startswith("test_"):
            fn()
            print("ok", name)

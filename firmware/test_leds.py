# Tests für leds.py – laufen mit pytest und mit `python firmware/test_leds.py`.
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from leds import frame, wheel

COLORS = [[i * 20, 255 - i * 20, i] for i in range(9)]
UP = [False] * 9


def cfg(effect, speed=5, press_color=None):
    return {"effect": effect, "brightness": 77, "speed": speed,
            "colors": COLORS, "press_color": press_color}


def valid(px):
    assert len(px) == 9
    for p in px:
        assert len(p) == 3 and all(type(v) is int and 0 <= v <= 255 for v in p), p


def test_off_and_static():
    assert frame(cfg("off"), 1.0, UP) == [(0, 0, 0)] * 9
    assert frame(cfg("static"), 1.0, UP) == [tuple(c) for c in COLORS]


def test_press_color_wins():
    pressed = [False] * 9
    pressed[4] = True
    for eff in ("off", "static", "rainbow", "breathe"):
        px = frame(cfg(eff, press_color=[1, 2, 3]), 0.3, pressed)
        assert px[4] == (1, 2, 3), eff
        valid(px)
    px = frame(cfg("static", press_color=None), 0.3, pressed)
    assert px[4] == tuple(COLORS[4])


def test_rainbow():
    px0 = frame(cfg("rainbow"), 0.0, UP)
    assert px0 == [wheel(i * 256 // 9) for i in range(9)]
    assert frame(cfg("rainbow"), 0.1, UP) != px0
    for t in (0.0, 0.37, 12.5, 100000.0):
        valid(frame(cfg("rainbow", speed=10), t, UP))


def test_breathe():
    assert frame(cfg("breathe"), 0.0, UP) == [(0, 0, 0)] * 9
    for speed in (1, 5, 10):
        assert frame(cfg("breathe", speed=speed), 6 / speed, UP) == [tuple(c) for c in COLORS]
    for t in (0.1, 0.77, 3.3, 99999.9):
        valid(frame(cfg("breathe"), t, UP))


def test_wheel():
    assert wheel(0) == (0, 255, 0)
    for pos in range(256):
        p = wheel(pos)
        assert all(0 <= v <= 255 for v in p)


if __name__ == "__main__":
    for name, fn in sorted(globals().items()):
        if name.startswith("test_"):
            fn()
            print("ok", name)

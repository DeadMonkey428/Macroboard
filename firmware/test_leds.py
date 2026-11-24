# Tests für leds.py – laufen mit pytest und mit `python firmware/test_leds.py`.
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from leds import FX, frame, wheel

COLORS = [[i * 20, 255 - i * 20, i] for i in range(9)]
UP = [False] * 9


def cfg(effect, speed=5, press_color=None, press_effect="off", press_dur=4):
    return {"effect": effect, "brightness": 77, "speed": speed, "colors": COLORS,
            "press_color": press_color, "press_effect": press_effect, "press_dur": press_dur}


def valid(px):
    assert len(px) == 9
    for p in px:
        assert len(p) == 3 and all(type(v) is int and 0 <= v <= 255 for v in p), p


def test_dim_is_key_colors_at_8_percent():
    assert frame(cfg("dim"), 1.0, UP) == [(int(c[0] * 0.08), int(c[1] * 0.08), int(c[2] * 0.08)) for c in COLORS]


def test_off_and_static():
    assert frame(cfg("off"), 1.0, UP) == [(0, 0, 0)] * 9
    assert frame(cfg("static"), 1.0, UP) == [tuple(c) for c in COLORS]


def test_glow_press_color_wins():
    pressed = [False] * 9
    pressed[4] = True
    for eff in ("off", "static", "rainbow", "breathe"):
        px = frame(cfg(eff, press_color=[1, 2, 3], press_effect="glow"), 0.3, pressed)
        assert px[4] == (1, 2, 3), eff
        valid(px)
    bunt = frame(cfg("static", press_effect="glow"), 0.3, pressed)[4]   # null = Bunt: Farbrad
    assert bunt != tuple(COLORS[4]) and bunt in [wheel(p) for p in range(256)]
    assert frame(cfg("static", press_color=[1, 2, 3], press_effect="off"), 0.3, pressed)[4] == tuple(COLORS[4])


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


NEW = ("wave", "spectrum", "comet", "plasma", "twinkle")
PRESS = ("glow", "fade", "ring", "cross", "flash", "off")
NEVER = [1000.0] * 9


def test_new_effects_valid_and_deterministic():
    for eff in NEW:
        for speed in (1, 5, 10):
            for t in (0.0, 0.37, 2.4, 6.0, 191.9):
                a = frame(cfg(eff, speed=speed), t, UP, NEVER)
                valid(a)
                assert a == frame(cfg(eff, speed=speed), t, UP, NEVER), eff  # gleiche Eingabe, gleiches Bild


def test_press_effects_valid_over_every_base():
    since = [0.0, 0.3, 0.75, 1.2, 1000.0, 0.05, 1.9, 1000.0, 0.5]
    pressed = [i % 4 == 0 for i in range(9)]
    for pe in PRESS:
        for eff in ("off", "static", "rainbow"):
            for pc in (None, [10, 200, 30]):
                for dur in (1, 4, 10):
                    valid(frame(cfg(eff, press_color=pc, press_effect=pe, press_dur=dur), 2.4, pressed, since))


def held(i):
    p = [False] * 9
    p[i] = True
    return p


def test_fade_full_while_held_then_fades_after_release():
    c = cfg("static", press_color=[10, 200, 30], press_effect="fade")   # Dauer 4 → 1 s
    base = frame(c, 1.0, UP, NEVER)
    since = list(NEVER)
    assert frame(c, 1.0, held(2), since)[2] == (10, 200, 30)
    since[2] = 0.0
    assert frame(c, 1.0, UP, since)[2] == (10, 200, 30)               # eben losgelassen
    since[2] = 0.5
    assert base[2] != frame(c, 1.0, UP, since)[2] != (10, 200, 30)    # halb verklungen
    since[2] = 1.0
    assert frame(c, 1.0, UP, since) == base                           # ganz verklungen
    since[2] = 0.5
    assert frame(cfg("static", press_color=[10, 200, 30], press_effect="fade", press_dur=10), 1.0, UP, since)[2]         != frame(c, 1.0, UP, since)[2]                                # Dauer wirkt


def test_ring_travels_outward():
    c = cfg("off", press_color=[0, 0, 255], press_effect="ring")
    since = list(NEVER)
    since[4] = 0.0                                                    # Mitte losgelassen
    near = frame(c, 0.0, UP, since)
    since[4] = 1.0 / 3                                                # Radius 1 erreicht (3 Felder je Dauer)
    ring = frame(c, 0.0, UP, since)
    assert near[4][2] > near[1][2]
    assert ring[1][2] > ring[4][2] and ring[1][2] > ring[0][2]
    since[4] = 1.0
    assert frame(c, 0.0, UP, since) == frame(c, 0.0, UP, NEVER)       # vorbei


def test_cross_lights_key_and_direct_neighbours():
    px = frame(cfg("off", press_color=[0, 0, 200], press_effect="cross"), 0.0, held(4), NEVER)
    assert px[4] == (0, 0, 200)
    assert all(0 < px[i][2] < 200 for i in (1, 3, 5, 7))
    assert all(px[i] == (0, 0, 0) for i in (0, 2, 6, 8))


def test_flash_lights_whole_board():
    c = cfg("off", press_color=[0, 0, 200], press_effect="flash")
    assert frame(c, 0.0, held(0), NEVER) == [(0, 0, 200)] * 9
    since = list(NEVER)
    since[7] = 0.5
    mid = frame(c, 0.0, UP, since)
    assert len(set(mid)) == 1 and 0 < mid[0][2] < 200
    since[7] = 1.0
    assert frame(c, 0.0, UP, since) == [(0, 0, 0)] * 9


def test_spectrum_all_keys_same_and_changes():
    px = frame(cfg("spectrum"), 0.5, UP)
    assert len(set(px)) == 1
    assert frame(cfg("spectrum"), 1.5, UP) != px


def test_wave_follows_diagonal():
    px = frame(cfg("wave"), 0.0, UP)
    assert px[1] == px[3] and px[2] == px[4] == px[6] and px[5] == px[7]  # gleiche Diagonale, gleiche Farbe
    assert px[0] != px[8]


def test_comet_head_runs_round_the_ring():
    ring = (0, 1, 2, 5, 8, 7, 6, 3)
    bright = lambda px: [sum(px[k]) for k in ring]
    b0 = bright(frame(cfg("comet"), 0.0, UP))
    assert b0.index(max(b0)) == 0                  # Kopf startet oben links
    b1 = bright(frame(cfg("comet", speed=5), 0.3, UP))  # 3,75 Positionen/s bei Tempo 5
    assert b1.index(max(b1)) == 1
    assert sum(frame(cfg("comet"), 0.0, UP)[4]) < max(b0)  # Mitte nur schwach


def test_twinkle_mostly_dark_uses_key_colors():
    lit = 0
    for k in range(40):
        for i, p in enumerate(frame(cfg("twinkle"), k * 0.137, UP)):
            if p != (0, 0, 0):
                lit += 1
                c = COLORS[i]
                assert all(p[j] <= c[j] for j in range(3))  # nie heller als die Tastenfarbe
    assert 0 < lit < 40 * 9 / 2


def test_effects_repeat_exactly_after_192s():
    # Die Effekt-Uhr läuft bei 192 s im Kreis. Kein Sprung dort ⇔ jeder Effekt ist 192-s-periodisch.
    # (Funkeln ist bewusst zufällig je Schritt und daher ausgenommen.)
    for eff in ("rainbow", "wave", "spectrum", "breathe", "comet", "plasma"):
        for speed in range(1, 11):
            for t in (0.0, 0.37, 5.5, 100.25):
                a = frame(cfg(eff, speed=speed), t, UP)
                b = frame(cfg(eff, speed=speed), t + 192, UP)
                diff = max(abs(x - y) for pa, pb in zip(a, b) for x, y in zip(pa, pb))
                assert diff <= 3, (eff, speed, t, diff)  # ±1 Farbton durch Gleitkomma-Rundung


def fx(effect, **params):
    c = cfg(effect)
    c["fx"] = {effect: params}
    return c


def test_fx_defaults_match_no_fx():
    for eff, params in FX.items():
        defaults = {p: d for p, (_lo, _hi, d) in params.items()}
        for t in (0.0, 0.37, 2.4, 100.25):
            assert frame(fx(eff, **defaults), t, UP) == frame(cfg(eff), t, UP), eff


def test_rainbow_and_plasma_width_change_spread():
    for eff in ("rainbow", "plasma"):
        assert frame(fx(eff, width=1), 1.0, UP) != frame(fx(eff, width=10), 1.0, UP), eff


def test_wave_direction():
    col = lambda px, x: [px[x], px[x + 3], px[x + 6]]  # noqa: E731
    h = frame(fx("wave", dir=1), 1.0, UP)  # waagrecht: Farbe wandert über x, Spalten einfarbig
    assert all(len(set(col(h, x))) == 1 for x in range(3)) and h[0] != h[1]
    v = frame(fx("wave", dir=2), 1.0, UP)  # senkrecht: Zeilen einfarbig
    assert all(len(set(v[y * 3:y * 3 + 3])) == 1 for y in range(3)) and v[0] != v[3]
    c = frame(fx("wave", dir=3), 1.0, UP)  # von der Mitte: alle Ecken gleich, Mitte anders
    assert c[0] == c[2] == c[6] == c[8] and c[4] != c[0]


def test_comet_tail_length():
    lit = lambda px: sum(1 for p in px if max(p) > 30)  # noqa: E731
    assert lit(frame(fx("comet", tail=1), 0.0, UP)) == 1
    assert lit(frame(fx("comet", tail=6), 0.0, UP)) > 3


def test_twinkle_density():
    on = lambda d: sum(  # noqa: E731
        sum(1 for p in frame(fx("twinkle", density=d), s / 15 + 0.03, UP) if max(p) > 0) for s in range(40))
    assert on(10) == 9 * 40
    assert on(1) < on(5) < on(10)


def test_breathe_low_and_dim_level():
    assert frame(fx("breathe", low=5), 0.0, UP) == [(int(c[0] * 0.5), int(c[1] * 0.5), int(c[2] * 0.5)) for c in COLORS]
    assert frame(fx("dim", level=10), 1.0, UP) == [(int(c[0] * 0.2), int(c[1] * 0.2), int(c[2] * 0.2)) for c in COLORS]


def test_since_is_optional():
    c = cfg("static", press_effect="fade")
    assert frame(c, 1.0, UP) == frame(c, 1.0, UP, NEVER)


if __name__ == "__main__":
    for name, fn in sorted(globals().items()):
        if name.startswith("test_"):
            fn()
            print("ok", name)

# Erzeugt desktop/src/lib/led_vectors.json aus firmware/leds.py (Referenz für leds.ts).
# Aufruf: python tools/gen_led_vectors.py
import itertools
import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "firmware"))

from leds import FX, frame  # noqa: E402

COLORS = [[i * 28, 255 - i * 25, (i * 97) % 256] for i in range(9)]
PRESSED = [i % 3 == 0 for i in range(9)]
EFFECTS = ("off", "static", "rainbow", "breathe", "wave", "spectrum", "comet", "plasma", "twinkle", "dim")
PRESS = ("glow", "fade", "ring", "cross", "flash", "off")
NEVER = [1000.0] * 9
RECENT = [0.0, 0.3, 0.75, 1.2, 1000.0, 0.05, 1.9, 1000.0, 0.5]  # s seit letztem Loslassen


def case(effect, speed, t, pressed, pc, since, pe, dur, fx=None, extra=None, status=None):
    leds = {"effect": effect, "brightness": 77, "speed": speed, "colors": COLORS, "press_color": pc,
            "press_effect": pe, "press_dur": dur}
    if fx is not None:
        leds["fx"] = fx
    leds.update(extra or {})
    return {"leds": leds, "t": t, "pressed": pressed, "since": since, "status": status,
            "out": [list(p) for p in frame(leds, t, pressed, since, status)]}


cases = []
for effect, speed, t, pressed, pc in itertools.product(
        EFFECTS, (1, 5, 10), (0, 0.37, 2.4, 191.9), (PRESSED, [False] * 9), ([255, 46, 136], None)):
    cases.append(case(effect, speed, t, pressed, pc, NEVER, "glow", 4))
for pe, effect, t, pressed, pc, since, dur in itertools.product(
        PRESS, ("off", "static", "rainbow", "dim"), (0, 2.4), (PRESSED, [False] * 9), ([255, 46, 136], None),
        (NEVER, RECENT), (1, 4, 10)):
    cases.append(case(effect, 5, t, pressed, pc, since, pe, dur))

# Effekt-Einstellungen: jeder Wert jeder Einstellung, sonst Standard
for effect, params in FX.items():
    for name, (lo, hi, _d) in params.items():
        for v in range(lo, hi + 1):
            for t in (0.37, 2.4, 100.25):
                cases.append(case(effect, 5, t, [False] * 9, None, NEVER, "off", 4, {effect: {name: v}}))

# Eigenes Muster: Schleife/Pendel, harter Wechsel/Überblenden, Verlauf, Tempo, Schritt mit 0 s
STEPS = [{"seconds": s, "colors": "".join("%02x%02x%02x" % tuple((v + k * 40) % 256 for v in c) for c in COLORS)}
         for k, s in enumerate((0.5, 1, 0, 0.35, 2))]
for mode, tr, grad, spd, n, t in itertools.product(("loop", "pingpong"), ("cut", "fade"), (False, True),
                                                   (0.25, 1, 2.55), (1, 2, 5), (0, 0.3, 0.49, 1.4, 3.77, 191.9)):
    cases.append(case("custom", 5, t, [False] * 9, None, NEVER, "off", 4,
                      extra={"pattern": STEPS[:n], "pattern_mode": mode, "pattern_transition": tr,
                             "pattern_gradient": grad, "pattern_speed": spd}))
cases.append(case("custom", 5, 1.0, [False] * 9, None, NEVER, "off", 4))  # ohne Muster: rot
cases.append(case("custom", 5, 1.0, [False] * 9, None, NEVER, "off", 4, extra={"pattern": [dict(STEPS[2])]}))

# Status vom PC: liegt über dem Grundeffekt (nicht über dem eigenen Muster), Druck-Effekt darüber
STATUS = [None, [255, 0, 0], None, None, [0, 255, 0], None, None, None, [1, 2, 3]]
for effect, pe, pressed in itertools.product(("rainbow", "static", "custom"), ("glow", "ring"), (PRESSED, [False] * 9)):
    cases.append(case(effect, 5, 2.4, pressed, [255, 46, 136], RECENT, pe, 4,
                      extra={"pattern": STEPS[:2]}, status=STATUS))

with open(os.path.join(ROOT, "desktop", "src", "lib", "led_vectors.json"), "w", newline="\n") as f:
    json.dump(cases, f, separators=(",", ":"))
    f.write("\n")
print(len(cases), "vectors")

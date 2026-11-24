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


def case(effect, speed, t, pressed, pc, since, pe, dur, fx=None):
    leds = {"effect": effect, "brightness": 77, "speed": speed, "colors": COLORS, "press_color": pc,
            "press_effect": pe, "press_dur": dur}
    if fx is not None:
        leds["fx"] = fx
    return {"leds": leds, "t": t, "pressed": pressed, "since": since,
            "out": [list(p) for p in frame(leds, t, pressed, since)]}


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

with open(os.path.join(ROOT, "desktop", "src", "lib", "led_vectors.json"), "w", newline="\n") as f:
    json.dump(cases, f, separators=(",", ":"))
    f.write("\n")
print(len(cases), "vectors")

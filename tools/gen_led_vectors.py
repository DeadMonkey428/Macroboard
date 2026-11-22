# Erzeugt desktop/src/lib/led_vectors.json aus firmware/leds.py (Referenz für leds.ts).
# Aufruf: python tools/gen_led_vectors.py
import itertools
import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "firmware"))

from leds import frame  # noqa: E402

COLORS = [[i * 28, 255 - i * 25, (i * 97) % 256] for i in range(9)]
PRESSED = [i % 3 == 0 for i in range(9)]
EFFECTS = ("off", "static", "rainbow", "breathe", "wave", "spectrum", "comet", "plasma",
           "twinkle", "reactive", "ripple")
NEVER = [1000.0] * 9
RECENT = [0.0, 0.3, 0.75, 1.2, 1000.0, 0.05, 1.9, 1000.0, 0.5]  # s seit letztem Druck

cases = []
for effect, speed, t, pressed, pc, since in itertools.product(
        EFFECTS, (1, 5, 10), (0, 0.37, 2.4, 191.9),
        (PRESSED, [False] * 9), ([255, 46, 136], None), (NEVER, RECENT)):
    leds = {"effect": effect, "brightness": 77, "speed": speed, "colors": COLORS, "press_color": pc}
    cases.append({"leds": leds, "t": t, "pressed": pressed, "since": since,
                  "out": [list(p) for p in frame(leds, t, pressed, since)]})

with open(os.path.join(ROOT, "desktop", "src", "lib", "led_vectors.json"), "w", newline="\n") as f:
    json.dump(cases, f, separators=(",", ":"))
    f.write("\n")
print(len(cases), "vectors")

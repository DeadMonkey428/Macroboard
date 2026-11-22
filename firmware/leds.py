# LED-Effekte: berechnet die 9 Farben für einen Zeitpunkt (ohne Helligkeit,
# die setzt main.py über pixels.brightness). Läuft in CircuitPython und CPython.
import math


def wheel(pos):
    if pos < 85:
        return (pos * 3, 255 - pos * 3, 0)
    if pos < 170:
        pos -= 85
        return (255 - pos * 3, 0, pos * 3)
    pos -= 170
    return (0, pos * 3, 255 - pos * 3)


def frame(leds, t, pressed):
    effect = leds["effect"]
    speed = leds["speed"]
    colors = leds["colors"]
    if effect == "rainbow":
        shift = int(t * speed * 20)
        px = [wheel((i * 256 // 9 + shift) & 255) for i in range(9)]
    elif effect == "static":
        px = [tuple(c) for c in colors]
    elif effect == "breathe":
        f = (1 - math.cos(2 * math.pi * t * speed / 12)) / 2
        px = [(int(c[0] * f), int(c[1] * f), int(c[2] * f)) for c in colors]
    else:
        px = [(0, 0, 0)] * 9
    pc = leds["press_color"]
    if pc is not None:
        px = [tuple(pc) if pressed[i] else px[i] for i in range(9)]
    return px

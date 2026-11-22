# LED-Effekte: berechnet die 9 Farben für einen Zeitpunkt (ohne Helligkeit,
# die setzt main.py über pixels.brightness). Läuft in CircuitPython und CPython.
# Die PC-App rechnet dieselben Formeln in desktop/src/lib/leds.ts nach (Testvektoren
# aus tools/gen_led_vectors.py halten beide gleich) – Änderungen hier immer dort spiegeln.
import math

RING = (0, 1, 2, 5, 8, 7, 6, 3)  # äußere Tasten im Uhrzeigersinn, für den Kometen
NEVER = 1000.0                    # "seit dem letzten Druck" für nie gedrückte Tasten
PLASMA_A = math.pi * 12 / 96
PLASMA_B = math.pi * 9 / 96
PLASMA_C = math.pi * 15 / 96


def wheel(pos):
    if pos < 85:
        return (pos * 3, 255 - pos * 3, 0)
    if pos < 170:
        pos -= 85
        return (255 - pos * 3, 0, pos * 3)
    pos -= 170
    return (0, pos * 3, 255 - pos * 3)


def _scale(c, f):
    return (int(c[0] * f), int(c[1] * f), int(c[2] * f))


def _mix(a, b, f):
    return (int(a[0] + (b[0] - a[0]) * f), int(a[1] + (b[1] - a[1]) * f), int(a[2] + (b[2] - a[2]) * f))


def _hash(n):
    # ponytail: einfacher LCG statt random – Vorschau in der App funkelt exakt wie das Board
    return (n * 1103515245 + 12345) % 2147483648


def frame(leds, t, pressed, since=None):
    """t: Effekt-Uhr in s; pressed: 9 bool; since: s seit letztem Druck je Taste (für reaktive Effekte)."""
    effect = leds["effect"]
    speed = leds["speed"]
    colors = leds["colors"]
    pc = leds["press_color"]
    if since is None:
        since = [NEVER] * 9
    if effect == "rainbow":
        shift = int(t * speed * 20)
        px = [wheel((i * 256 // 9 + shift) & 255) for i in range(9)]
    elif effect == "static":
        px = [tuple(c) for c in colors]
    elif effect == "breathe":
        f = (1 - math.cos(2 * math.pi * t * speed / 12)) / 2
        px = [_scale(c, f) for c in colors]
    elif effect == "spectrum":
        px = [wheel(int(t * speed * 20) & 255)] * 9
    elif effect == "wave":
        shift = int(t * speed * 20)
        px = [wheel((shift - (i % 3 + i // 3) * 40) & 255) for i in range(9)]
    elif effect == "comet":
        # Faktoren so gewählt, dass bei 192 s (Effekt-Uhr läuft im Kreis) ganze Runden enden – kein Sprung
        head = (t * speed * 0.75) % 8
        color = wheel(int(t * 28 / 3) & 255)
        px = [_scale(color, 0.08)] * 9  # Mitte glimmt schwach
        for k in range(8):
            tail = (head - k) % 8  # Abstand hinter dem Kopf
            px[RING[k]] = _scale(color, max(0.0, 1 - tail / 3) if tail < 3 else 0.0)
    elif effect == "plasma":
        px = []
        for i in range(9):
            x, y = i % 3, i // 3
            # Frequenzen = Vielfache von π/96 → nach 192 s ganze Perioden, kein Sprung
            v = (math.sin(x * 0.9 + t * speed * PLASMA_A) + math.sin(y * 0.9 + t * speed * PLASMA_B)
                 + math.sin((x + y) * 0.7 + t * speed * PLASMA_C))
            px.append(wheel(int((v + 3) / 6 * 255) & 255))
    elif effect == "twinkle":
        pos = t * speed * 3
        step = int(pos)
        glow = math.sin((pos - step) * math.pi)
        px = [_scale(colors[i], glow) if _hash(step * 9 + i) % 4 == 0 else (0, 0, 0) for i in range(9)]
    elif effect == "reactive":
        flash = pc if pc is not None else (255, 255, 255)
        dur = 7.5 / speed
        px = [_mix(_scale(colors[i], 0.08), flash, 1.0 if pressed[i] else max(0.0, 1 - since[i] / dur))
              for i in range(9)]
    elif effect == "ripple":
        px = [_scale(c, 0.08) for c in colors]
        for j in range(9):
            age = since[j]
            if age >= 2.0:
                continue
            radius = age * speed * 1.2
            fade = 1 - age / 2.0
            ring_color = pc if pc is not None else wheel((j * 28 + int(t * 40)) & 255)
            for i in range(9):
                d = math.sqrt((i % 3 - j % 3) ** 2 + (i // 3 - j // 3) ** 2)
                f = max(0.0, 1 - abs(d - radius) / 0.8) * fade
                if f > 0:
                    lit = _scale(ring_color, f)
                    px[i] = (max(px[i][0], lit[0]), max(px[i][1], lit[1]), max(px[i][2], lit[2]))
    else:
        px = [(0, 0, 0)] * 9
    if pc is not None:
        px = [tuple(pc) if pressed[i] else px[i] for i in range(9)]
    return px

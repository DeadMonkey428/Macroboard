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
# Einstellungen je Effekt: Name -> (min, max, Standard). Der Standard ergibt das Bild von Firmware 0.11.
FX = {
    "rainbow": {"width": (1, 10, 5)},
    "wave": {"width": (1, 10, 5), "dir": (0, 3, 0)},  # dir: diagonal, waagrecht, senkrecht, von der Mitte
    "plasma": {"width": (1, 10, 5)},
    "comet": {"tail": (1, 7, 3)},
    "twinkle": {"density": (1, 10, 3)},
    "breathe": {"low": (0, 9, 0)},
    "dim": {"level": (1, 10, 4)},
}


def _p(leds, effect, name):
    v = (leds.get("fx") or {}).get(effect, {}).get(name)
    return FX[effect][name][2] if v is None else v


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


_RED = "ff0000" * 9
_decoded = {}


def _rgb9(text):
    """ "rrggbb"×9 → 9 Farben; gemerkt, damit das Board nicht jedes Bild neu zerlegt."""
    if text not in _decoded:
        if len(_decoded) > 40:  # ponytail: Muster gewechselt → einfach alles vergessen
            _decoded.clear()
        _decoded[text] = [(int(text[i:i + 2], 16), int(text[i + 2:i + 4], 16), int(text[i + 4:i + 6], 16))
                          for i in range(0, 54, 6)]
    return _decoded[text]


def _pattern_frame(leds, t):
    pattern = leds.get("pattern") or [{"seconds": 1, "colors": _RED}]
    order = list(pattern)
    if leds.get("pattern_mode") == "pingpong" and len(pattern) > 2:
        order.extend(pattern[-2:0:-1])
    order = [step for step in order if step["seconds"] > 0]
    if not order:
        current = _rgb9(pattern[0]["colors"])
        if leds.get("pattern_gradient"):
            current = [_mix(current[0], current[8], i / 8) for i in range(9)]
        return current
    speed = max(0.25, min(3, leds.get("pattern_speed", 1)))
    duration = lambda step: step["seconds"] / speed
    cycle = sum(duration(step) for step in order)
    pos = t % cycle
    index = 0
    while index < len(order) - 1 and pos >= duration(order[index]):
        pos -= duration(order[index])
        index += 1
    step = order[index]
    next_step = order[(index + 1) % len(order)]

    current = _rgb9(step["colors"])
    target = _rgb9(next_step["colors"])
    if leds.get("pattern_gradient"):
        start, end = current[0], current[8]
        current = [_mix(start, end, i / 8) for i in range(9)]
        start, end = target[0], target[8]
        target = [_mix(start, end, i / 8) for i in range(9)]

    if leds.get("pattern_transition") == "fade":
        step_duration = duration(step)
        fade_duration = min(0.25, step_duration / 2)
        fade_start = step_duration - fade_duration
        if pos >= fade_start:
            progress = max(0, min(1, (pos - fade_start) / fade_duration))
            return [_mix(current[i], target[i], progress) for i in range(9)]
    return current


def _hash(n):
    # ponytail: einfacher LCG statt random – Vorschau in der App funkelt exakt wie das Board
    return (n * 1103515245 + 12345) % 2147483648


def frame(leds, t, pressed, since=None, status=None):
    """t: Effekt-Uhr in s; pressed: 9 bool; since: s seit letztem Druck je Taste (für reaktive Effekte)."""
    effect = leds["effect"]
    speed = leds["speed"]
    colors = leds["colors"]
    if since is None:
        since = [NEVER] * 9
    if effect == "rainbow":
        shift = int(t * speed * 20)
        w = _p(leds, "rainbow", "width")
        px = [wheel((i * 256 * w // 45 + shift) & 255) for i in range(9)]
    elif effect == "custom":
        px = [tuple(c) for c in _pattern_frame(leds, t)]
    elif effect == "static":
        px = [tuple(c) for c in colors]
    elif effect == "breathe":
        lo = _p(leds, "breathe", "low") / 10
        f = lo + (1 - lo) * (1 - math.cos(2 * math.pi * t * speed / 12)) / 2
        px = [_scale(c, f) for c in colors]
    elif effect == "dim":  # Tastenfarben schwach – Grund für die Druck-Effekte (früher Reaktiv/Ripple)
        f = 0.02 * _p(leds, "dim", "level")
        px = [_scale(c, f) for c in colors]
    elif effect == "spectrum":
        px = [wheel(int(t * speed * 20) & 255)] * 9
    elif effect == "wave":
        shift = int(t * speed * 20)
        step = 8 * _p(leds, "wave", "width")
        d = _p(leds, "wave", "dir")
        pos = [(x + y, x, y, abs(x - 1) + abs(y - 1))[d] for x, y in ((i % 3, i // 3) for i in range(9))]
        px = [wheel((shift - pos[i] * step) & 255) for i in range(9)]
    elif effect == "comet":
        # Faktoren so gewählt, dass bei 192 s (Effekt-Uhr läuft im Kreis) ganze Runden enden – kein Sprung
        head = (t * speed * 0.75) % 8
        color = wheel(int(t * 28 / 3) & 255)
        length = _p(leds, "comet", "tail")
        px = [_scale(color, 0.08)] * 9  # Mitte glimmt schwach
        for k in range(8):
            tail = (head - k) % 8  # Abstand hinter dem Kopf
            px[RING[k]] = _scale(color, max(0.0, 1 - tail / length) if tail < length else 0.0)
    elif effect == "plasma":
        px = []
        k = _p(leds, "plasma", "width") / 5
        for i in range(9):
            x, y = i % 3, i // 3
            # Frequenzen = Vielfache von π/96 → nach 192 s ganze Perioden, kein Sprung
            v = (math.sin(x * 0.9 * k + t * speed * PLASMA_A) + math.sin(y * 0.9 * k + t * speed * PLASMA_B)
                 + math.sin((x + y) * 0.7 * k + t * speed * PLASMA_C))
            px.append(wheel(int((v + 3) / 6 * 255) & 255))
    elif effect == "twinkle":
        pos = t * speed * 3
        step = int(pos)
        glow = math.sin((pos - step) * math.pi)
        dens = _p(leds, "twinkle", "density")
        px = [_scale(colors[i], glow) if _hash(step * 9 + i) % 10 < dens else (0, 0, 0) for i in range(9)]
    else:
        px = [(0, 0, 0)] * 9
    if status is not None and effect != "custom":
        px = [px[i] if c is None else tuple(c) for i, c in enumerate(status)]
    return press(leds, px, t, pressed, since)


def _pcolor(pc, j, t):
    # null = Bunt: Farbrad, wechselt mit der Zeit und je Taste (40·192 = 30·256 → kein Sprung am Uhr-Ende)
    return tuple(pc) if pc is not None else wheel((j * 28 + int(t * 40)) & 255)


def press(leds, px, t, pressed, since):
    """Tastendruck-Effekt über dem Grundbild: gedrückt voll, ab dem Loslassen (since) in press_dur·0,25 s aus."""
    pe = leds["press_effect"]
    pc = leds["press_color"]
    dur = leds["press_dur"] * 0.25
    f = [1.0 if pressed[j] else max(0.0, 1 - since[j] / dur) for j in range(9)]
    if pe == "glow":
        return [_pcolor(pc, i, t) if pressed[i] else px[i] for i in range(9)]
    if pe == "fade":
        return [_mix(px[i], _pcolor(pc, i, t), f[i]) if f[i] > 0 else px[i] for i in range(9)]
    if pe == "flash":
        j = max(range(9), key=lambda k: f[k])  # stärkste Taste bestimmt Farbe und Stärke
        if f[j] <= 0:
            return px
        c = _pcolor(pc, j, t)
        return [_mix(p, c, f[j]) for p in px]
    if pe not in ("cross", "ring"):  # off
        return px
    out = list(px)
    for j in range(9):
        if f[j] <= 0:
            continue
        c = _pcolor(pc, j, t)
        for i in range(9):
            dx, dy = i % 3 - j % 3, i // 3 - j // 3
            if pe == "cross":
                d = abs(dx) + abs(dy)
                g = 0.0 if d > 1 else f[j] * (1.0 if d == 0 else 0.6)
            else:
                # Ring läuft in einer Dauer 3 Felder weit (über das ganze Board) und verblasst dabei
                g = max(0.0, 1 - abs(math.sqrt(dx * dx + dy * dy) - (1 - f[j]) * 3) / 0.8) * f[j]
            if g > 0:
                out[i] = _mix(out[i], c, g)
    return out

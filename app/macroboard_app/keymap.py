"""HID-Tastencodes (Usage Page 0x07), Scancode-Tabellen und Anzeigenamen.

Windows: Qt nativeScanCode() = Scancode-Set 1, erweiterte Tasten 0x100|code (oder 0xE000|code).
Linux:   Qt nativeScanCode() = evdev-Code (input-event-codes.h) + 8.
"""
import sys

# HID-Usage -> (US-Name, Windows-Set-1-Scancode, Linux-evdev-Code)
_TABLE = {}
for _i, (_c, _w, _e) in enumerate(zip(
        "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
        (0x1E, 0x30, 0x2E, 0x20, 0x12, 0x21, 0x22, 0x23, 0x17, 0x24, 0x25, 0x26, 0x32,
         0x31, 0x18, 0x19, 0x10, 0x13, 0x1F, 0x14, 0x16, 0x2F, 0x11, 0x2D, 0x15, 0x2C),
        (30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50,
         49, 24, 25, 16, 19, 31, 20, 22, 47, 17, 45, 21, 44))):
    _TABLE[0x04 + _i] = (_c, _w, _e)
for _i, _c in enumerate("1234567890"):
    _TABLE[0x1E + _i] = (_c, 0x02 + _i, 2 + _i)
for _i in range(10):  # F1-F10
    _TABLE[0x3A + _i] = ("F%d" % (_i + 1), 0x3B + _i, 59 + _i)
for _i, _w in enumerate((0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6A, 0x6B, 0x6C, 0x6D, 0x6E, 0x76)):
    _TABLE[0x68 + _i] = ("F%d" % (_i + 13), _w, 183 + _i)  # F13-F24
_TABLE.update({
    0x28: ("Enter", 0x1C, 28),
    0x29: ("Esc", 0x01, 1),
    0x2A: ("Backspace", 0x0E, 14),
    0x2B: ("Tab", 0x0F, 15),
    0x2C: ("Space", 0x39, 57),
    0x2D: ("-", 0x0C, 12),
    0x2E: ("=", 0x0D, 13),
    0x2F: ("[", 0x1A, 26),
    0x30: ("]", 0x1B, 27),
    0x31: ("\\", 0x2B, 43),
    0x32: ("Non-US #", None, None),  # ponytail: teilt Scancode 0x2B/KEY_BACKSLASH mit 0x31, nur manuell wählbar
    0x33: (";", 0x27, 39),
    0x34: ("'", 0x28, 40),
    0x35: ("`", 0x29, 41),
    0x36: (",", 0x33, 51),
    0x37: (".", 0x34, 52),
    0x38: ("/", 0x35, 53),
    0x39: ("CapsLock", 0x3A, 58),
    0x44: ("F11", 0x57, 87),
    0x45: ("F12", 0x58, 88),
    0x46: ("PrintScreen", 0x137, 99),
    0x47: ("ScrollLock", 0x46, 70),
    0x48: ("Pause", 0x45, 119),
    0x49: ("Insert", 0x152, 110),
    0x4A: ("Home", 0x147, 102),
    0x4B: ("PageUp", 0x149, 104),
    0x4C: ("Delete", 0x153, 111),
    0x4D: ("End", 0x14F, 107),
    0x4E: ("PageDown", 0x151, 109),
    0x4F: ("Right", 0x14D, 106),
    0x50: ("Left", 0x14B, 105),
    0x51: ("Down", 0x150, 108),
    0x52: ("Up", 0x148, 103),
    0x53: ("NumLock", 0x145, 69),
    0x54: ("Num /", 0x135, 98),
    0x55: ("Num *", 0x37, 55),
    0x56: ("Num -", 0x4A, 74),
    0x57: ("Num +", 0x4E, 78),
    0x58: ("Num Enter", 0x11C, 96),
    0x59: ("Num 1", 0x4F, 79),
    0x5A: ("Num 2", 0x50, 80),
    0x5B: ("Num 3", 0x51, 81),
    0x5C: ("Num 4", 0x4B, 75),
    0x5D: ("Num 5", 0x4C, 76),
    0x5E: ("Num 6", 0x4D, 77),
    0x5F: ("Num 7", 0x47, 71),
    0x60: ("Num 8", 0x48, 72),
    0x61: ("Num 9", 0x49, 73),
    0x62: ("Num 0", 0x52, 82),
    0x63: ("Num .", 0x53, 83),
    0x64: ("Non-US \\", 0x56, 86),
    0x65: ("Menu", 0x15D, 127),
    0x66: ("Power", 0x15E, 116),
    0x67: ("Num =", 0x59, 117),
    224: ("Strg links", 0x1D, 29),
    225: ("Shift links", 0x2A, 42),
    226: ("Alt links", 0x38, 56),
    227: ("Win links", 0x15B, 125),
    228: ("Strg rechts", 0x11D, 97),
    229: ("Shift rechts", 0x36, 54),
    230: ("AltGr", 0x138, 100),
    231: ("Win rechts", 0x15C, 126),
})

KEYS = {c: v[0] for c, v in sorted(_TABLE.items()) if c < 224}
MODIFIERS = {c: v[0] for c, v in sorted(_TABLE.items()) if c >= 224}
SCANCODES = {c: (v[1], v[2]) for c, v in _TABLE.items() if v[1] is not None}  # HID -> (win, evdev)
_FROM_WIN = {w: c for c, (w, e) in SCANCODES.items()}
_FROM_EVDEV = {e: c for c, (w, e) in SCANCODES.items()}

_SHORT_MODIFIERS = {224: "Strg", 225: "Shift", 226: "Alt", 227: "Win",
                    228: "Strg", 229: "Shift", 230: "AltGr", 231: "Win"}

CONSUMER = {233: "Lauter", 234: "Leiser", 226: "Stumm", 205: "Play/Pause",
            181: "Weiter", 182: "Zurück", 402: "Rechner"}


def scancode_to_hid(scancode, platform):
    if platform == "win32":
        if scancode & 0xFF00 == 0xE000:
            scancode = 0x100 | (scancode & 0xFF)
        return _FROM_WIN.get(scancode)
    if platform.startswith("linux"):
        return _FROM_EVDEV.get(scancode - 8)
    return None


def _localized_name(code):
    """Name der Taste im aktuellen Windows-Layout, sonst ""."""
    if sys.platform != "win32" or code not in SCANCODES:
        return ""
    try:
        import ctypes
        sc = SCANCODES[code][0]
        lparam = ((sc & 0xFF) << 16) | ((1 if sc & 0x100 else 0) << 24)
        buf = ctypes.create_unicode_buffer(64)
        n = ctypes.windll.user32.GetKeyNameTextW(lparam, buf, 64)
        name = buf.value[:n].strip()
        return "" if name.startswith("(") else name  # z. B. Num / -> " (ZEHNERTASTATUR)"
    except Exception:
        return ""


def key_label(code):
    if code in MODIFIERS:
        return MODIFIERS[code]
    return _localized_name(code) or KEYS.get(code) or "0x%02X" % code


def action_label(entry):
    kind = entry.get("type")
    if kind == "consumer":
        code = entry["code"]
        return CONSUMER.get(code) or "Medien 0x%02X" % code
    if kind == "combo":
        codes = entry["codes"]
        parts = []
        # Reihenfolge Strg, Shift, Alt/AltGr, Win; links/rechts zusammengefasst
        for c in sorted((c for c in codes if c in MODIFIERS), key=lambda c: ((c - 224) % 4, c)):
            if _SHORT_MODIFIERS[c] not in parts:
                parts.append(_SHORT_MODIFIERS[c])
        parts += [key_label(c) for c in codes if c not in MODIFIERS]
        return "+".join(parts)
    return "—"

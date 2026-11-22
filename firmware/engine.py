# Tasten-Engine: übersetzt Taste runter/hoch in HID-Codes zum Drücken/Loslassen.
# Zähler pro Code, damit ein gemeinsamer Modifier (z. B. Strg auf zwei Tasten)
# erst losgelassen wird, wenn die letzte Taste losgelassen ist.
# Läuft in CircuitPython und CPython.

REPEAT_CODES = (233, 234)  # nur Lauter/Leiser wiederholen; Stumm/Play würden sonst ständig umschalten
REPEAT_DELAY_MS = 500
REPEAT_EVERY_MS = 100


class KeyEngine:
    def __init__(self):
        self._keys = []
        self._held = {}  # Taste -> (kbd-Codes, consumer-Code) wie beim Drücken
        self._kbd = {}   # Code -> Anzahl gedrückter Tasten
        self._cc = {}
        self._repeat_at = {}  # Taste -> nächster Wiederholzeitpunkt (ms)

    def set_keys(self, keys):
        self._keys = keys

    def down(self, i, now=0):
        if i in self._held:
            return [], None
        e = self._keys[i]
        codes = list(e["codes"]) if e["type"] == "combo" else []
        cc = e["code"] if e["type"] == "consumer" else None
        self._held[i] = (codes, cc)
        if cc in REPEAT_CODES:
            self._repeat_at[i] = now + REPEAT_DELAY_MS
        press = [c for c in codes if _inc(self._kbd, c)]
        return press, cc if cc is not None and _inc(self._cc, cc) else None

    def up(self, i):
        if i not in self._held:
            return [], None
        codes, cc = self._held.pop(i)
        self._repeat_at.pop(i, None)
        release = [c for c in codes if _dec(self._kbd, c)]
        return release, cc if cc is not None and _dec(self._cc, cc) else None

    def repeats(self, now):
        """Consumer-Codes, die jetzt erneut angetippt werden sollen (gehaltenes Lauter/Leiser)."""
        out = []
        for i, t in list(self._repeat_at.items()):
            if now >= t:
                out.append(self._held[i][1])
                self._repeat_at[i] = now + REPEAT_EVERY_MS
        return out


def _inc(counts, code):
    counts[code] = counts.get(code, 0) + 1
    return counts[code] == 1


def _dec(counts, code):
    counts[code] -= 1
    if counts[code]:
        return False
    del counts[code]
    return True

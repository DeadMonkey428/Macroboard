# Tasten-Engine: übersetzt Taste runter/hoch in HID-Codes zum Drücken/Loslassen, löst Gesten (Halten, Doppelt)
# und Ebene 2 auf. Zähler pro Code, damit ein gemeinsamer Modifier (z. B. Strg auf zwei Tasten)
# erst losgelassen wird, wenn die letzte Taste losgelassen ist.
# Läuft in CircuitPython und CPython.
#
# Ergebnis jeder Methode: Liste von Schritten, in dieser Reihenfolge ausführen:
#   ("fire", slot_id, type)      – Geste aufgelöst (Ereignis an die App; host-Aktionen startet die App)
#   ("press", codes, cc)         – HID drücken (codes: Tastatur, cc: Medien-Code oder None)
#   ("release", codes, cc)       – HID loslassen

REPEAT_CODES = (233, 234)  # nur Lauter/Leiser wiederholen; Stumm/Play würden sonst ständig umschalten
REPEAT_DELAY_MS = 500
REPEAT_EVERY_MS = 100
HOLD_MS = 400    # ponytail: feste Zeiten; einstellbar machen, falls Tom sie anders braucht
DOUBLE_MS = 250
_NONE = {"type": "none"}


class KeyEngine:
    def __init__(self):
        self._keys = [_NONE] * 9
        self._layer = [_NONE] * 9
        self.reset()

    def reset(self):
        """Alles vergessen (nach release_all): gehaltene Tasten, offene Gesten, Ebene."""
        self._held = {}     # Taste -> (kbd-Codes, consumer-Code, ist Ebenen-Taste)
        self._pending = {}  # Taste -> [Eintrag, Slot-ID, gedrückt seit, losgelassen um oder None]
        self._layers = 0    # gehaltene Ebenen-Tasten
        self._kbd = {}      # Code -> Anzahl gedrückter Tasten
        self._cc = {}
        self._repeat_at = {}  # Taste -> nächster Wiederholzeitpunkt (ms)

    def set_keys(self, keys, layer=None):
        self._keys = keys
        self._layer = layer or [_NONE] * 9

    def down(self, i, now):
        if i in self._held:
            return []
        p = self._pending.get(i)
        if p is not None:
            if p[3] is None:
                return []
            del self._pending[i]  # zweiter Druck im Doppelt-Fenster
            return self._start(i, p[0]["double"], p[1] + ".double", now)
        e, sid = self._entry(i)
        if "hold" in e or "double" in e:
            self._pending[i] = [e, sid, now, None]
            return []
        return self._start(i, e, sid, now)

    def up(self, i, now):
        p = self._pending.get(i)
        if p is not None:
            if p[3] is None:
                if "double" in p[0]:
                    p[3] = now
                    return []
                del self._pending[i]
                return self._tap(i, p[0], p[1], now)
            return []
        if i not in self._held:
            return []
        codes, cc, is_layer = self._held.pop(i)
        self._repeat_at.pop(i, None)
        if is_layer:
            self._layers -= 1
            return []
        release = [c for c in codes if _dec(self._kbd, c)]
        cc = cc if cc is not None and _dec(self._cc, cc) else None
        return [("release", release, cc)] if release or cc is not None else []

    def tick(self, now):
        """Offene Gesten, deren Zeit abgelaufen ist, auflösen."""
        out = []
        for i, p in list(self._pending.items()):
            e, sid, down_at, up_at = p
            if up_at is None and "hold" in e and now - down_at >= HOLD_MS:
                del self._pending[i]
                out += self._start(i, e["hold"], sid + ".hold", now)
            elif up_at is not None and now - up_at >= DOUBLE_MS:
                del self._pending[i]
                out += self._tap(i, e, sid, now)
        return out

    def repeats(self, now):
        """Consumer-Codes, die jetzt erneut angetippt werden sollen (gehaltenes Lauter/Leiser)."""
        out = []
        for i, t in list(self._repeat_at.items()):
            if now >= t:
                out.append(self._held[i][1])
                self._repeat_at[i] = now + REPEAT_EVERY_MS
        return out

    def _entry(self, i):
        e = self._layer[i]
        if self._layers and (e["type"] != "none" or "hold" in e or "double" in e):
            return e, "L%d" % i
        return self._keys[i], str(i)

    def _start(self, i, e, sid, now):
        t = e["type"]
        if t == "none":
            return []
        out = [("fire", sid, t)]
        if t == "layer":
            self._held[i] = ([], None, True)
            self._layers += 1
            return out
        codes = list(e["codes"]) if t == "combo" else []
        cc = e["code"] if t == "consumer" else None
        self._held[i] = (codes, cc, False)
        if cc in REPEAT_CODES:
            self._repeat_at[i] = now + REPEAT_DELAY_MS
        press = [c for c in codes if _inc(self._kbd, c)]
        cc = cc if cc is not None and _inc(self._cc, cc) else None
        if press or cc is not None:
            out.append(("press", press, cc))
        return out

    def _tap(self, i, e, sid, now):
        """Verzögert erkanntes Tippen: kurz drücken und gleich loslassen."""
        return self._start(i, e, sid, now) + self.up(i, now)


def _inc(counts, code):
    counts[code] = counts.get(code, 0) + 1
    return counts[code] == 1


def _dec(counts, code):
    counts[code] -= 1
    if counts[code]:
        return False
    del counts[code]
    return True

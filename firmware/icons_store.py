# OLED-Icons als Dateien auf dem Board (/icons/<taste>.bin, 360 Bytes SSD1306-Seitenformat).
# Läuft in CircuitPython und CPython.
import os

ICON_BYTES = 360  # 72×40 Pixel, 5 Seiten × 72 Spalten


def parse_oled_slots(text):
    """'1,2,3' (Tastennummern mit Display) → [0, 1, 2]. Ungültiges wird ignoriert.
    Nötig, weil das Auswählen eines *leeren* Mux-Kanals den Multiplexer bis zum Stromzyklus lahmlegt –
    die Firmware darf nur Plätze ansprechen, an denen wirklich ein Display steckt."""
    slots = []
    for part in (text or "").split(","):
        part = part.strip()
        if part.isdigit() and 1 <= int(part) <= 9 and int(part) - 1 not in slots:
            slots.append(int(part) - 1)
    return sorted(slots)


def format_oled_slots(slots):
    """[0, 1, 4] → '1,2,5' (Gegenstück zu parse_oled_slots)."""
    return ",".join(str(k + 1) for k in sorted(slots))


def set_setting(text, name, value):
    """Setzt `NAME = "value"` in settings.toml-Text; Kommentare und andere Zeilen bleiben (auch CRLF)."""
    lines = text.split("\n")
    new = '%s = "%s"' % (name, value)  # ponytail: kein Escaping, Werte sind nur Ziffern und Kommas
    found = False
    for i, line in enumerate(lines):
        if "=" in line and line.split("=")[0].strip() == name:
            lines[i] = new + ("\r" if line.endswith("\r") else "")
            found = True
    if found:
        return "\n".join(lines)
    if text and not text.endswith("\n"):
        text += "\n"
    return text + new + "\n"


class IconStore:
    def __init__(self, root="/icons", writable=True):
        self.root = root
        self.writable = writable  # False im Update-Modus (Laufwerk gehört dann Windows)

    def path(self, key):
        return "%s/%d.bin" % (self.root, key)

    def load(self, key):
        """Icon oder None (fehlt, falsche Länge, Lesefehler) – nie eine Ausnahme."""
        try:
            with open(self.path(key), "rb") as f:
                data = f.read(ICON_BYTES + 1)  # nie eine riesige Datei in den RAM lesen
        except OSError:
            return None
        return data if len(data) == ICON_BYTES else None

    def save(self, key, data):
        """False, wenn nicht beschreibbar. Schreibt nur, wenn sich der Inhalt ändert (Flash schonen)."""
        if not self.writable:
            return False
        if self.load(key) == data:
            return True
        try:
            os.mkdir(self.root)
        except OSError:
            pass  # existiert schon
        with open(self.path(key), "wb") as f:
            f.write(data)
        return True

    def clear(self, key):
        if not self.writable:
            return
        try:
            os.remove(self.path(key))
        except OSError:
            pass

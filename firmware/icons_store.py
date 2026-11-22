# OLED-Icons als Dateien auf dem Board (/icons/<taste>.bin, 360 Bytes SSD1306-Seitenformat).
# Läuft in CircuitPython und CPython.
import os

ICON_BYTES = 360  # 72×40 Pixel, 5 Seiten × 72 Spalten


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
                data = f.read()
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

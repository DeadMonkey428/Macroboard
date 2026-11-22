# Firmware-Update über den Datenkanal (Protokoll v4): Dateien als <pfad>.new schreiben, dann alle
# auf einmal prüfen (Größe, CRC32) und ersetzen. Läuft in CircuitPython und CPython.
import binascii
import os

MAX_CHUNK = 1024  # Bytes roh pro write_file
ALLOWED = ("main.py", "boot.py", "protocol.py", "engine.py", "leds.py", "icons_store.py",
           "files.py", "font5x8.bin")


def check_path(path):
    """Nur Firmware-Dateien und lib/…; nie settings.toml, code.py, /icons, kein .., kein absoluter Pfad."""
    if not isinstance(path, str) or "\\" in path:
        raise ValueError("Pfad nicht erlaubt")
    parts = path.split("/")
    if path in ALLOWED or (len(parts) > 1 and parts[0] == "lib"
                           and all(p not in ("", ".", "..") for p in parts)):
        return path
    raise ValueError("Pfad nicht erlaubt: %s" % path)


def _size(p):
    try:
        return os.stat(p)[6]
    except OSError:
        return None


UPDATE_MARKER = ".update_ok"


class FileWriter:
    def __init__(self, root, writable):
        self.root = root.rstrip("/")
        self.writable = writable  # False im Update-Modus (Laufwerk gehört dann Windows)
        self.reload_pending = False  # setzt protocol nach erfolgreichem commit_files
        self.failed = False  # bei jedem Fehler in write/commit → main.py blinkt rot und setzt zurück

    def write(self, path, offset, data):
        try:
            return self._write(path, offset, data)
        except Exception:
            self.failed = True
            raise

    def commit(self, files):
        try:
            self._commit(files)
        except Exception:
            self.failed = True
            raise
        # Markierung: die neue Firmware leuchtet beim ersten Start grün und löscht sie (main.py)
        with open(self.root + "/" + UPDATE_MARKER, "wb") as f:
            f.write(b"1")

    def _full(self, path):
        return self.root + "/" + check_path(path)

    def _check_writable(self):
        if not self.writable:
            raise ValueError("update_mode")

    def _write(self, path, offset, data):
        """Hängt data an <path>.new an (offset 0 legt neu an) → neue Größe."""
        self._check_writable()
        new = self._full(path) + ".new"
        if type(offset) is not int or offset < 0:
            raise ValueError("offset muss eine Zahl >= 0 sein")
        if len(data) > MAX_CHUNK:
            raise ValueError("höchstens %d Bytes pro Stück" % MAX_CHUNK)
        if offset:
            size = _size(new) or 0
            if size != offset:
                raise ValueError("offset passt nicht: %s.new hat %d Bytes" % (path, size))
        else:
            d = self.root
            for part in path.split("/")[:-1]:  # lib-Unterordner anlegen, eine Ebene nach der anderen
                d += "/" + part
                try:
                    os.mkdir(d)
                except OSError:
                    pass  # existiert schon
        with open(new, "ab" if offset else "wb") as f:
            f.write(data)
        return offset + len(data)

    def _commit(self, files):
        """Prüft alle .new (Größe, CRC32); nur wenn alle stimmen: alt → .bak, .new → Datei."""
        self._check_writable()
        if not isinstance(files, list) or not files:
            raise ValueError("files muss eine nicht leere Liste sein")
        targets = []
        for e in files:
            if not isinstance(e, dict):
                raise ValueError("files: Eintrag muss ein Objekt sein")
            full = self._full(e.get("path"))
            if full in targets:
                raise ValueError("files: doppelt: %s" % e["path"])
            size, crc = e.get("size"), e.get("crc32")
            if type(size) is not int or type(crc) is not int:
                raise ValueError("files: size und crc32 müssen Zahlen sein")
            if _size(full + ".new") != size:
                raise ValueError("Größe stimmt nicht: %s" % e["path"])
            if _crc32(full + ".new") != crc:
                raise ValueError("CRC32 stimmt nicht: %s" % e["path"])
            targets.append(full)
        # ponytail: Ersetzen ist pro Datei nicht atomar; Stromausfall mittendrin → .bak/.new liegen noch da
        for full in targets:
            if _size(full) is not None:
                try:
                    os.remove(full + ".bak")
                except OSError:
                    pass
                os.rename(full, full + ".bak")
            os.rename(full + ".new", full)


def _crc32(p):
    crc = 0
    with open(p, "rb") as f:
        while True:
            chunk = f.read(512)  # häppchenweise, damit große Dateien nicht ganz in den RAM müssen
            if not chunk:
                return crc & 0xFFFFFFFF
            crc = binascii.crc32(chunk, crc)

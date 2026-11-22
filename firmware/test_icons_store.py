# Tests für icons_store.py – laufen mit pytest und mit `python firmware/test_icons_store.py`.
import os
import shutil
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from icons_store import ICON_BYTES, IconStore

DATA = bytes(range(256)) + bytes(ICON_BYTES - 256)


def store(writable=True):
    root = os.path.join(tempfile.mkdtemp(), "icons")  # Ordner existiert noch nicht
    return IconStore(root, writable), root


def test_missing_or_broken_files_load_as_none():
    s, root = store()
    assert s.load(0) is None
    os.makedirs(root)
    with open(s.path(1), "wb") as f:
        f.write(b"\x01" * 359)  # zu kurz
    assert s.load(1) is None
    shutil.rmtree(os.path.dirname(root))


def test_save_load_roundtrip_and_only_writes_on_change():
    s, root = store()
    assert s.save(3, DATA) is True
    assert s.load(3) == DATA
    m = os.stat(s.path(3)).st_mtime_ns
    os.utime(s.path(3), ns=(0, 0))  # Markierung: wird bei erneutem Schreiben überschrieben
    assert s.save(3, DATA) is True  # gleiche Daten → nicht schreiben
    assert os.stat(s.path(3)).st_mtime_ns == 0
    assert s.save(3, bytes(ICON_BYTES)) is True
    assert os.stat(s.path(3)).st_mtime_ns != 0 and m
    shutil.rmtree(os.path.dirname(root))


def test_not_writable_returns_false_and_writes_nothing():
    s, root = store(writable=False)
    assert s.save(0, DATA) is False
    assert not os.path.exists(root)


def test_clear_removes_file_and_is_quiet_when_missing():
    s, root = store()
    s.save(2, DATA)
    s.clear(2)
    assert s.load(2) is None
    s.clear(2)  # nochmal: kein Fehler
    shutil.rmtree(os.path.dirname(root))


def test_parse_oled_slots():
    from icons_store import parse_oled_slots
    assert parse_oled_slots("1,2,3,4,5") == [0, 1, 2, 3, 4]      # Tastennummern 1–9 → Index 0–8
    assert parse_oled_slots(" 9, 1 ,1") == [0, 8]                 # Leerzeichen, Doppelte, sortiert
    assert parse_oled_slots("") == [] and parse_oled_slots(None) == []
    assert parse_oled_slots("0,10,x,3") == [2]                    # Ungültiges wird ignoriert


def test_format_oled_slots_roundtrip():
    from icons_store import format_oled_slots, parse_oled_slots
    assert format_oled_slots([4, 0, 1]) == "1,2,5"
    assert format_oled_slots([]) == ""
    for slots in ([0, 1, 2, 3, 4], [8], [0, 8], []):
        assert parse_oled_slots(format_oled_slots(slots)) == slots


def test_set_setting_replaces_keeps_rest():
    from icons_store import set_setting
    text = '# Kommentar\n# MACROBOARD_OLEDS = "9"\nMACROBOARD_OLEDS = "1,2,3"\nMACROBOARD_OLEDS_X = "7"\nOTHER=1\n'
    assert set_setting(text, "MACROBOARD_OLEDS", "1,5") == (
        '# Kommentar\n# MACROBOARD_OLEDS = "9"\nMACROBOARD_OLEDS = "1,5"\nMACROBOARD_OLEDS_X = "7"\nOTHER=1\n')
    assert set_setting('A=1\nMACROBOARD_OLEDS="1"', "MACROBOARD_OLEDS", "2") == 'A=1\nMACROBOARD_OLEDS = "2"'
    assert set_setting("A=1\r\nB = 2\r\n", "B", "3") == 'A=1\r\nB = "3"\r\n'   # CRLF bleibt


def test_set_setting_appends():
    from icons_store import set_setting
    assert set_setting("", "B", "1") == 'B = "1"\n'
    assert set_setting("A=1", "B", "1") == 'A=1\nB = "1"\n'                    # fehlender Zeilenumbruch
    assert set_setting("# B = 0\n", "B", "") == '# B = 0\nB = ""\n'


if __name__ == "__main__":
    for name, fn in sorted(globals().items()):
        if name.startswith("test_"):
            fn()
            print("ok", name)

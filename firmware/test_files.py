# Tests für files.py – laufen mit pytest und mit `python firmware/test_files.py`.
import binascii
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from files import FileWriter


def writer(writable=True):
    root = tempfile.mkdtemp()
    return FileWriter(root, writable), root


def read(root, path):
    with open(os.path.join(root, path), "rb") as f:
        return f.read()


def put(root, path, data):
    with open(os.path.join(root, path), "wb") as f:
        f.write(data)


def raises(fn, *args):
    try:
        fn(*args)
    except ValueError as e:
        assert str(e), "Fehlertext leer"
        return str(e)
    raise AssertionError("ValueError erwartet: %r" % (args,))


def entry(path, data):
    return {"path": path, "size": len(data), "crc32": binascii.crc32(data) & 0xFFFFFFFF}


def test_whitelist():
    w, root = writer()
    for bad in ("settings.toml", "code.py", "../x", "/main.py", "lib/../boot.py", "icons/0.bin",
                "lib", "lib/", "lib//x.py", "lib/./x.py", "lib\\x.py", "main.py/", "MAIN.PY", "", None, 3):
        raises(w.write, bad, 0, b"x")
        raises(w.commit, [entry(bad, b"x")] if isinstance(bad, str) else [{"path": bad}])
    assert os.listdir(root) == []
    for good in ("main.py", "boot.py", "protocol.py", "engine.py", "leds.py", "icons_store.py",
                 "files.py", "font5x8.bin", "lib/x.mpy", "lib/adafruit_hid/keyboard.mpy"):
        assert w.write(good, 0, b"ok") == 2, good
    assert read(root, "lib/adafruit_hid/keyboard.mpy.new") == b"ok"


def test_chunked_write_and_offset():
    w, root = writer()
    assert w.write("main.py", 0, b"abc") == 3
    assert w.write("main.py", 3, b"de") == 5
    assert "5" in raises(w.write, "main.py", 3, b"x")          # offset ≠ aktuelle Größe
    raises(w.write, "main.py", 6, b"x")
    raises(w.write, "boot.py", 1, b"x")                        # .new fehlt
    raises(w.write, "main.py", -1, b"x")
    raises(w.write, "main.py", True, b"x")
    raises(w.write, "main.py", "0", b"x")
    raises(w.write, "main.py", 5, bytes(1025))                 # > 1024 Bytes roh
    assert read(root, "main.py.new") == b"abcde"
    assert w.write("main.py", 0, b"neu") == 3                  # offset 0 legt neu an
    assert read(root, "main.py.new") == b"neu"
    assert w.write("main.py", 3, bytes(1024)) == 1027
    assert not os.path.exists(os.path.join(root, "main.py"))   # write ersetzt nie die echte Datei


def test_commit_success_with_bak():
    w, root = writer()
    put(root, "main.py", b"alt")
    put(root, "main.py.bak", b"uralt")
    data = bytes(range(256)) * 5                               # mehrere CRC-Häppchen
    w.write("main.py", 0, data[:1000])
    w.write("main.py", 1000, data[1000:])
    w.write("lib/neu/x.mpy", 0, b"lib")                        # neue Datei ohne Vorgänger
    assert w.commit([entry("main.py", data), entry("lib/neu/x.mpy", b"lib")]) is None
    assert read(root, "main.py") == data and read(root, "main.py.bak") == b"alt"
    assert read(root, "lib/neu/x.mpy") == b"lib"
    assert not os.path.exists(os.path.join(root, "lib/neu/x.mpy.bak"))
    assert sorted(os.listdir(root)) == [".update_ok", "lib", "main.py", "main.py.bak"]


def test_commit_failure_leaves_everything():
    w, root = writer()
    put(root, "main.py", b"alt")
    put(root, "boot.py", b"altboot")
    w.write("main.py", 0, b"neu")
    w.write("boot.py", 0, b"neuboot")
    good, boot = entry("main.py", b"neu"), entry("boot.py", b"neuboot")
    before = sorted(os.listdir(root))
    for files in ([good, dict(boot, crc32=boot["crc32"] ^ 1)],    # CRC falsch
                  [good, dict(boot, size=boot["size"] + 1)],      # Größe falsch
                  [good, entry("leds.py", b"x")],                  # .new fehlt
                  [good, good],                                    # doppelt
                  [good, dict(boot, size="7")], [good, dict(boot, crc32=None)], [good, "boot.py"],
                  [], None, {"path": "main.py"}):
        raises(w.commit, files)
        assert sorted(os.listdir(root)) == before, files
        assert read(root, "main.py") == b"alt" and read(root, "boot.py") == b"altboot"
    w.commit([good, boot])                                         # danach klappt es
    assert read(root, "main.py") == b"neu" and read(root, "boot.py.bak") == b"altboot"


def test_success_marker_and_failed_flag():
    # Grün nach Update: commit legt .update_ok an, die neue Firmware leuchtet beim Start grün und löscht ihn.
    # Rot bei Fehlern: write/commit setzen `failed`, main.py blinkt rot und setzt es zurück.
    w, root = writer()
    assert w.failed is False
    raises(w.write, "settings.toml", 0, b"x")
    assert w.failed is True
    w.failed = False
    w.write("main.py", 0, b"neu")
    raises(w.commit, [dict(entry("main.py", b"neu"), crc32=1)])
    assert w.failed is True and not os.path.exists(os.path.join(root, ".update_ok"))
    w.failed = False
    w.commit([entry("main.py", b"neu")])
    assert w.failed is False and os.path.exists(os.path.join(root, ".update_ok"))


def test_not_writable():
    w, root = writer(writable=False)
    assert raises(w.write, "main.py", 0, b"x") == "update_mode"
    assert raises(w.commit, [entry("main.py", b"x")]) == "update_mode"
    assert os.listdir(root) == []


if __name__ == "__main__":
    for name, fn in sorted(globals().items()):
        if name.startswith("test_"):
            fn()
            print("ok", name)

from macroboard_app import keymap
from macroboard_app.keymap import (
    CONSUMER, KEYS, MODIFIERS, SCANCODES, action_label, key_label, scancode_to_hid,
)


def test_scancode_windows():
    assert scancode_to_hid(0x1E, "win32") == 4
    assert scancode_to_hid(0x1D, "win32") == 224
    assert scancode_to_hid(0x11D, "win32") == 228
    assert scancode_to_hid(0xE01D, "win32") == 228
    assert scancode_to_hid(0x15B, "win32") == 227
    assert scancode_to_hid(0x138, "win32") == 230
    assert scancode_to_hid(0x137, "win32") == 0x46  # Druck
    assert scancode_to_hid(0x145, "win32") == 0x53  # NumLock
    assert scancode_to_hid(0x45, "win32") == 0x48   # Pause
    assert scancode_to_hid(0x48, "win32") == 0x60   # Num 8
    assert scancode_to_hid(0x148, "win32") == 0x52  # Pfeil hoch
    assert scancode_to_hid(0x11C, "win32") == 0x58  # Num Enter
    assert scancode_to_hid(0x1C, "win32") == 0x28   # Enter


def test_scancode_linux():
    assert scancode_to_hid(38, "linux") == 4
    assert scancode_to_hid(37, "linux") == 224
    assert scancode_to_hid(119 + 8, "linux") == 0x48  # Pause
    assert scancode_to_hid(103 + 8, "linux") == 0x52  # Pfeil hoch
    assert scancode_to_hid(111 + 8, "linux") == 0x4C  # Entf


def test_scancode_unknown():
    assert scancode_to_hid(0, "win32") is None
    assert scancode_to_hid(0x1FF, "win32") is None
    assert scancode_to_hid(0, "linux") is None
    assert scancode_to_hid(0x1E, "darwin") is None


def test_roundtrip_all_keys():
    # 0x32 (Non-US #) teilt sich Scancode/evdev mit 0x31 (Backslash), nur manuell wählbar.
    for code in list(KEYS) + list(MODIFIERS):
        if code == 0x32:
            continue
        win, evdev = SCANCODES[code]
        assert scancode_to_hid(win, "win32") == code, hex(code)
        if win & 0x100:
            assert scancode_to_hid(0xE000 | (win & 0xFF), "win32") == code, hex(code)
        assert scancode_to_hid(evdev + 8, "linux") == code, hex(code)
    assert set(KEYS) == set(range(0x04, 0x74))
    assert set(MODIFIERS) == set(range(224, 232))


def test_action_label_combo():
    label = action_label({"type": "combo", "codes": [224, 225, 16]})
    assert label.startswith("Strg")
    assert label.count("+") == 2


def test_action_label_modifiers_first(monkeypatch):
    monkeypatch.setattr(keymap, "_localized_name", lambda code: "")
    assert action_label({"type": "combo", "codes": [16, 225, 224]}) == "Strg+Shift+M"
    assert action_label({"type": "combo", "codes": [224, 228, 4]}) == "Strg+A"
    assert action_label({"type": "combo", "codes": [230, 227, 4]}) == "AltGr+Win+A"


def test_action_label_other():
    assert action_label({"type": "consumer", "code": 233}) == "Lauter"
    assert action_label({"type": "consumer", "code": 0x1A0}) == "Medien 0x1A0"
    assert action_label({"type": "none"}) == "—"
    assert CONSUMER[402] == "Rechner"


def test_key_label(monkeypatch):
    monkeypatch.setattr(keymap, "_localized_name", lambda code: "")
    assert key_label(4) == "A"
    assert key_label(0xFF) == "0xFF"
    assert key_label(230) == "AltGr"
    monkeypatch.setattr(keymap, "_localized_name", lambda code: "Leer")
    assert key_label(0x2C) == "Leer"
    assert key_label(224) == "Strg links"  # Modifier immer deutsch aus der Tabelle


def test_key_label_real():
    # ohne Monkeypatch: echter Aufruf darf nicht abstürzen und liefert Text
    for code in list(KEYS) + list(MODIFIERS) + [0xFF]:
        assert isinstance(key_label(code), str) and key_label(code)

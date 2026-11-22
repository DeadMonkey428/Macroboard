import copy
import os

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import pytest
from PySide6.QtCore import QEvent, Qt
from PySide6.QtGui import QKeyEvent
from PySide6.QtWidgets import QApplication

from macroboard_app.client import BoardError, ConnectionLost
from macroboard_app.ui import KeyDialog, MainWindow

app = QApplication.instance() or QApplication([])

NONE = {"type": "none"}
CONFIG = {"keys": [{"type": "consumer", "code": 233}] + [NONE] * 8,
          "leds": {"effect": "rainbow", "brightness": 77, "speed": 5,
                   "colors": [[255, 255, 255]] * 9, "press_color": [255, 255, 255]}}


class FakeClient:
    port = "COM14"

    def __init__(self):
        self.config = copy.deepcopy(CONFIG)
        self.sent = []
        self.fail = None

    def get_config(self):
        self._maybe_fail()
        return copy.deepcopy(self.config)

    def set_config(self, config, save=True):
        self._maybe_fail()
        self.sent.append((copy.deepcopy(config), save))

    def _maybe_fail(self):
        if self.fail:
            raise self.fail

    def close(self):
        pass


def window(client=None):
    client = client or FakeClient()
    w = MainWindow(finder=lambda: client)
    w.errors = []
    w.show_error = w.errors.append
    return w, client


def key(dialog, kind, scancode):
    ev = QKeyEvent(kind, Qt.Key_unknown, Qt.NoModifier, scancode, 0, 0)
    return dialog.eventFilter(dialog, ev)


# --- KeyDialog ---

def test_dialog_roundtrip():
    for entry in ({"type": "combo", "codes": [224, 4]}, {"type": "consumer", "code": 234}, NONE):
        assert KeyDialog(entry).result_entry() == entry


def test_dialog_record_windows_scancodes(monkeypatch):
    monkeypatch.setattr("sys.platform", "win32")
    d = KeyDialog(NONE)
    d.start_recording()
    assert key(d, QEvent.KeyPress, 0x1D)      # Strg links – Ereignis wird geschluckt
    key(d, QEvent.KeyPress, 0x2A)             # Shift links
    assert key(d, QEvent.KeyPress, 0x01)      # Esc wird geschluckt – schließt den Dialog nicht
    key(d, QEvent.KeyPress, 0x01)             # Autorepeat – kein Doppel
    key(d, QEvent.KeyRelease, 0x01)
    assert d.recording
    key(d, QEvent.KeyRelease, 0x2A)
    key(d, QEvent.KeyRelease, 0x1D)
    assert not d.recording
    assert d.result_entry() == {"type": "combo", "codes": [224, 225, 41]}
    assert not key(d, QEvent.KeyPress, 0x01)  # nach der Aufnahme wieder normale Tasten


def test_dialog_manual_editor():
    d = KeyDialog(NONE)
    d.set_modifiers([227])                    # Win links
    d.add_key(7)                              # D
    assert d.result_entry() == {"type": "combo", "codes": [227, 7]}
    d.add_key(7)                              # doppelt -> ignoriert
    assert d.result_entry()["codes"] == [227, 7]
    d.add_key(0x68)                           # F13
    assert d.result_entry()["codes"] == [227, 7, 0x68]


def test_dialog_max_six_keys():
    d = KeyDialog(NONE)
    for c in range(4, 12):
        d.add_key(c)
    assert d.result_entry()["codes"] == [4, 5, 6, 7, 8, 9]


def test_dialog_empty_combo_is_none():
    d = KeyDialog({"type": "combo", "codes": [4]})
    d.clear_combo()
    assert d.result_entry() == NONE


def test_dialog_consumer_choice():
    d = KeyDialog(NONE)
    d.choose_consumer(205)
    assert d.result_entry() == {"type": "consumer", "code": 205}


# --- MainWindow ---

def test_connect_and_labels():
    w, _ = window()
    assert "COM14" in w.status_text()
    assert w.tile_text(0) == "Lauter" and w.tile_text(1) == "—"
    assert not w.dirty


def test_edit_save_marks_dirty_and_saves():
    w, c = window()
    w.set_key(1, {"type": "combo", "codes": [224, 4]})
    assert w.dirty and w.windowTitle().endswith("*")
    w.save_to_board()
    assert c.sent[-1] == (w.config, True) and c.sent[-1][0]["keys"][1]["codes"] == [224, 4]
    assert not w.dirty


def test_discard_restores_last_saved():
    w, c = window()
    w.set_key(1, {"type": "combo", "codes": [224, 4]})
    w.send_preview(dict(w.config["leds"], effect="off"))
    w.discard()
    assert w.config == CONFIG and not w.dirty
    assert c.sent[-1] == (CONFIG, False)


def test_preview_sends_only_leds():
    w, c = window()
    leds = dict(CONFIG["leds"], effect="static")
    w.send_preview(leds)
    assert c.sent[-1] == ({"leds": leds}, False)


def test_not_found():
    w = MainWindow(finder=lambda: None)
    assert "nicht gefunden" in w.status_text()
    assert w.client is None and not w.tiles_enabled()


def test_connection_lost_and_reconnect():
    w, c = window()
    c.fail = ConnectionLost("weg")
    w.save_to_board()
    assert w.client is None and "verloren" in w.status_text() and not w.tiles_enabled()
    c.fail = None
    w.connect_board()
    assert w.client is c and w.tiles_enabled()


def test_board_error_shows_message():
    w, c = window()
    w.set_key(1, {"type": "combo", "codes": [224, 4]})
    c.fail = BoardError("keys[0].codes: doppelte Codes")
    w.save_to_board()
    assert w.errors == ["keys[0].codes: doppelte Codes"]
    assert w.client is c and w.dirty  # verbunden bleiben, Änderung nicht als gespeichert markieren


# --- Beleuchtung ---

def test_led_panel_loads_config():
    w, _ = window()
    p = w.leds_panel
    assert (p.effect(), p.brightness(), p.speed()) == ("rainbow", 77, 5)


def test_led_changes_are_throttled_into_one_preview():
    w, c = window()
    p = w.leds_panel
    for b in (10, 20, 30):
        p.set_brightness(b)
    p.set_effect("static")
    p.set_color(0, [255, 0, 0])
    assert w.dirty and c.sent == []
    p.flush()
    want = dict(CONFIG["leds"], brightness=30, effect="static", colors=[[255, 0, 0]] + [[255, 255, 255]] * 8)
    assert c.sent == [({"leds": want}, False)]
    p.flush()
    assert len(c.sent) == 1  # nichts mehr offen


def test_led_timer_sends_by_itself():
    from PySide6.QtTest import QTest
    w, c = window()
    w.leds_panel.set_speed(9)
    QTest.qWait(300)
    assert len(c.sent) == 1 and c.sent[0][0]["leds"]["speed"] == 9


def test_press_color_none():
    w, c = window()
    w.leds_panel.set_press_color(None)
    w.leds_panel.flush()
    assert c.sent[-1][0]["leds"]["press_color"] is None


def test_discard_reloads_led_panel():
    w, _ = window()
    w.leds_panel.set_effect("off")
    w.leds_panel.flush()
    w.discard()
    assert w.leds_panel.effect() == "rainbow" and not w.dirty


def test_led_panel_disabled_without_board():
    assert not MainWindow(finder=lambda: None).leds_panel.isEnabled()


def test_closing_dialog_while_recording_releases_keyboard(monkeypatch):
    monkeypatch.setattr("sys.platform", "win32")
    d = KeyDialog(NONE)
    d.start_recording()
    key(d, QEvent.KeyPress, 0x1D)
    key(d, QEvent.KeyPress, 0x1E)   # A – noch gehalten, als OK geklickt wird
    d.done(1)
    assert not d.recording
    assert not key(d, QEvent.KeyPress, 0x1E)  # Filter weg: Tastatur gehört wieder der App
    assert d.result_entry() == {"type": "combo", "codes": [224, 4]}  # bis dahin Aufgenommenes bleibt

"""Hauptfenster und Tasten-Dialog der MacroBoard-App."""
import copy
import sys

from PySide6.QtCore import QEvent, Qt, QTimer
from PySide6.QtGui import QColor
from PySide6.QtWidgets import (
    QApplication, QCheckBox, QColorDialog, QComboBox, QDialog, QDialogButtonBox, QGridLayout, QGroupBox,
    QHBoxLayout, QLabel, QMainWindow, QMessageBox, QPushButton, QRadioButton, QSlider, QVBoxLayout, QWidget,
)

from .client import BoardError, ConnectionLost, find_board
from .keymap import CONSUMER, KEYS, MODIFIERS, action_label, scancode_to_hid

NONE = {"type": "none"}
MAX_KEYS = 6    # Tasten ohne Modifier pro Kombination (Protokoll)
MAX_CODES = 8   # Codes gesamt pro Kombination (Protokoll)
_FAILED = object()


def _fits(codes, code):
    if code in codes or len(codes) >= MAX_CODES:
        return False
    return code in MODIFIERS or len([c for c in codes if c not in MODIFIERS]) < MAX_KEYS


class KeyDialog(QDialog):
    def __init__(self, entry, parent=None):
        super().__init__(parent)
        self.setWindowTitle("Taste belegen")
        self.recording = False
        self._codes = list(entry.get("codes", []))
        self._down = set()
        self._rec = []

        self._combo_rb = QRadioButton("Tastenkombination")
        self._consumer_rb = QRadioButton("Medientaste")
        self._none_rb = QRadioButton("Nichts")
        {"combo": self._combo_rb, "consumer": self._consumer_rb}.get(entry["type"], self._none_rb).setChecked(True)

        self._preview = QLabel()
        self._record_btn = QPushButton("Aufnehmen")
        self._record_btn.clicked.connect(self.start_recording)
        clear_btn = QPushButton("Leeren")
        clear_btn.clicked.connect(self.clear_combo)

        self._mod_boxes = {}
        mods = QGridLayout()
        for n, (code, name) in enumerate(MODIFIERS.items()):
            box = QCheckBox(name)
            box.toggled.connect(self._modifiers_toggled)
            self._mod_boxes[code] = box
            mods.addWidget(box, n // 4, n % 4)  # Zeile 0 links, Zeile 1 rechts

        self._key_list = QComboBox()
        for code, name in KEYS.items():
            self._key_list.addItem(name, code)
        add_btn = QPushButton("Hinzufügen")
        add_btn.clicked.connect(lambda: self.add_key(self._key_list.currentData()))

        self._consumer = QComboBox()
        for code, name in CONSUMER.items():
            self._consumer.addItem(name, code)
        if entry["type"] == "consumer":
            if self._consumer.findData(entry["code"]) < 0:
                self._consumer.addItem(action_label(entry), entry["code"])
            self._consumer.setCurrentIndex(self._consumer.findData(entry["code"]))
        self._consumer.activated.connect(lambda _: self._consumer_rb.setChecked(True))

        combo_box = QGroupBox()
        cl = QVBoxLayout(combo_box)
        row = QHBoxLayout()
        row.addWidget(self._preview, 1)
        row.addWidget(self._record_btn)
        row.addWidget(clear_btn)
        cl.addLayout(row)
        cl.addWidget(QLabel("Oder von Hand (z. B. für Win+D, Alt+Tab, F13–F24):"))
        cl.addLayout(mods)
        row = QHBoxLayout()
        row.addWidget(self._key_list, 1)
        row.addWidget(add_btn)
        cl.addLayout(row)

        buttons = QDialogButtonBox(QDialogButtonBox.Ok | QDialogButtonBox.Cancel)
        buttons.accepted.connect(self.accept)
        buttons.rejected.connect(self.reject)

        lay = QVBoxLayout(self)
        lay.addWidget(self._combo_rb)
        lay.addWidget(combo_box)
        lay.addWidget(self._consumer_rb)
        lay.addWidget(self._consumer)
        lay.addWidget(self._none_rb)
        lay.addWidget(buttons)
        self._refresh()

    # --- Bearbeiten ---

    def set_modifiers(self, codes):
        keys = [c for c in self._codes if c not in MODIFIERS]
        self._codes = list(codes)[:MAX_CODES - len(keys)] + keys
        self._combo_rb.setChecked(True)
        self._refresh()

    def add_key(self, code):
        if _fits(self._codes, code):
            self._codes.append(code)
        self._combo_rb.setChecked(True)
        self._refresh()

    def clear_combo(self):
        self._codes = []
        self._refresh()

    def choose_consumer(self, code):
        self._consumer.setCurrentIndex(self._consumer.findData(code))
        self._consumer_rb.setChecked(True)

    def result_entry(self):
        if self._combo_rb.isChecked() and self._codes:
            return {"type": "combo", "codes": list(self._codes)}
        if self._consumer_rb.isChecked():
            return {"type": "consumer", "code": self._consumer.currentData()}
        return dict(NONE)

    def _modifiers_toggled(self):
        self.set_modifiers([c for c, box in self._mod_boxes.items() if box.isChecked()])

    def _refresh(self):
        self._preview.setText(action_label({"type": "combo", "codes": self._codes}) if self._codes else "—")
        for code, box in self._mod_boxes.items():
            box.blockSignals(True)
            box.setChecked(code in self._codes)
            box.blockSignals(False)

    # --- Aufnehmen: physische Tasten über den Scancode, unabhängig vom Layout ---

    def start_recording(self):
        self.recording = True
        self._down, self._rec = set(), []
        self._combo_rb.setChecked(True)
        self._record_btn.setText("Kombination drücken …")
        QApplication.instance().installEventFilter(self)

    def _stop_recording(self):
        self.recording = False
        self._record_btn.setText("Aufnehmen")
        QApplication.instance().removeEventFilter(self)
        if self._rec:
            self._codes = self._rec
        self._refresh()

    def done(self, result):
        # OK/Abbrechen mit der Maus während der Aufnahme: Filter muss weg, sonst schluckt er alle Tasten der App
        if self.recording:
            self._stop_recording()
        super().done(result)

    def eventFilter(self, obj, ev):
        if not self.recording or ev.type() not in (QEvent.KeyPress, QEvent.KeyRelease):
            return False
        if ev.isAutoRepeat():
            return True
        sc = ev.nativeScanCode()
        if ev.type() == QEvent.KeyPress:
            self._down.add(sc)
            hid = scancode_to_hid(sc, sys.platform)
            if hid is not None and _fits(self._rec, hid):
                self._rec.append(hid)
        else:
            self._down.discard(sc)
            if not self._down and self._rec:  # fertig, wenn alles losgelassen ist
                self._stop_recording()
        return True  # auch Esc/Tab/Enter gehören zur Kombination, nicht zum Dialog


EFFECTS = (("off", "Aus"), ("static", "Statisch"), ("rainbow", "Regenbogen"), ("breathe", "Atmen"))
PREVIEW_MS = 100  # höchstens ~10 Vorschau-Nachrichten pro Sekunde


class LedPanel(QGroupBox):
    """Beleuchtung: jede Änderung geht gedrosselt als Vorschau (save:false) ans Board."""

    def __init__(self, window):
        super().__init__("Beleuchtung")
        self._win = window
        self._timer = QTimer(self)
        self._timer.setSingleShot(True)
        self._timer.setInterval(PREVIEW_MS)
        self._timer.timeout.connect(self.flush)
        self._pending = False

        self._effect = QComboBox()
        for key, name in EFFECTS:
            self._effect.addItem(name, key)
        self._effect.currentIndexChanged.connect(lambda _: self.set_effect(self._effect.currentData()))
        self._brightness = QSlider(Qt.Horizontal)
        self._brightness.setRange(0, 255)
        self._brightness.valueChanged.connect(self.set_brightness)
        self._speed = QSlider(Qt.Horizontal)
        self._speed.setRange(1, 10)
        self._speed.valueChanged.connect(self.set_speed)

        colors = QGridLayout()
        self._color_btns = []
        for i in range(9):
            b = QPushButton(str(i + 1))
            b.setMinimumSize(40, 28)
            b.clicked.connect(lambda _=False, i=i: self._pick_color(i))
            colors.addWidget(b, i // 3, i % 3)
            self._color_btns.append(b)
        self._press_btn = QPushButton()
        self._press_btn.clicked.connect(self._pick_press_color)
        self._press_none = QCheckBox("keine")
        self._press_none.toggled.connect(
            lambda off: self.set_press_color(None if off else (self._leds()["press_color"] or [255, 255, 255])))

        form = QGridLayout(self)
        form.addWidget(QLabel("Effekt"), 0, 0)
        form.addWidget(self._effect, 0, 1)
        form.addWidget(QLabel("Helligkeit"), 1, 0)
        form.addWidget(self._brightness, 1, 1)
        form.addWidget(QLabel("Tempo"), 2, 0)
        form.addWidget(self._speed, 2, 1)
        form.addWidget(QLabel("Farben\n(statisch/atmen)"), 3, 0)
        form.addLayout(colors, 3, 1)
        press = QHBoxLayout()
        press.addWidget(self._press_btn, 1)
        press.addWidget(self._press_none)
        form.addWidget(QLabel("Beim Drücken"), 4, 0)
        form.addLayout(press, 4, 1)

    # --- Werte (auch für Tests) ---

    def effect(self):
        return self._effect.currentData()

    def brightness(self):
        return self._brightness.value()

    def speed(self):
        return self._speed.value()

    def set_effect(self, key):
        self._change("effect", key)

    def set_brightness(self, value):
        self._change("brightness", value)

    def set_speed(self, value):
        self._change("speed", value)

    def set_color(self, i, rgb):
        colors = [list(c) for c in self._leds()["colors"]]
        colors[i] = list(rgb)
        self._change("colors", colors)

    def set_press_color(self, rgb):
        self._change("press_color", None if rgb is None else list(rgb))

    def load(self, leds):
        """Widgets auf `leds` setzen, ohne Änderungen auszulösen."""
        widgets = (self._effect, self._brightness, self._speed, self._press_none)
        for w in widgets:
            w.blockSignals(True)
        self._effect.setCurrentIndex(self._effect.findData(leds["effect"]))
        self._brightness.setValue(leds["brightness"])
        self._speed.setValue(leds["speed"])
        self._press_none.setChecked(leds["press_color"] is None)
        for w in widgets:
            w.blockSignals(False)
        for i, (b, c) in enumerate(zip(self._color_btns, leds["colors"])):
            _paint(b, c, str(i + 1))
        _paint(self._press_btn, leds["press_color"], "")

    def flush(self):
        self._timer.stop()
        if self._pending:
            self._pending = False
            self._win.send_preview(self._leds())

    # --- intern ---

    def _leds(self):
        return self._win.config["leds"]

    def _change(self, field, value):
        if self._win.config is None:
            return
        self._win.config["leds"] = dict(self._leds(), **{field: value})
        self._win.dirty = True
        self._win._refresh()
        self._pending = True
        if not self._timer.isActive():  # Drosseln, nicht Entprellen: beim Ziehen alle 100 ms senden
            self._timer.start()

    def _pick_color(self, i):
        c = QColorDialog.getColor(QColor(*self._leds()["colors"][i]), self, "Farbe Taste %d" % (i + 1))
        if c.isValid():
            self.set_color(i, [c.red(), c.green(), c.blue()])

    def _pick_press_color(self):
        c = QColorDialog.getColor(QColor(*(self._leds()["press_color"] or [255, 255, 255])), self,
                                  "Farbe beim Drücken")
        if c.isValid():
            self.set_press_color([c.red(), c.green(), c.blue()])


def _paint(button, rgb, label):
    if rgb is None:
        button.setStyleSheet("")
        button.setText(label or "—")
        return
    button.setText(label)
    text = "#000" if sum(rgb) > 380 else "#fff"
    button.setStyleSheet("background-color: rgb(%d,%d,%d); color: %s;" % (*rgb, text))


class MainWindow(QMainWindow):
    def __init__(self, finder=find_board):
        super().__init__()
        self._finder = finder
        self.client = None
        self.config = None
        self.saved = None   # zuletzt vom Board geladen/gespeichert – Basis für „Verwerfen“
        self.dirty = False

        self._status = QLabel()
        rescan = QPushButton("Neu suchen")
        rescan.clicked.connect(self.connect_board)
        top = QHBoxLayout()
        top.addWidget(self._status, 1)
        top.addWidget(rescan)

        grid = QGridLayout()
        self._tiles = []
        for i in range(9):
            b = QPushButton()
            b.setMinimumSize(140, 70)
            b.clicked.connect(lambda _=False, i=i: self._edit(i))
            grid.addWidget(b, i // 3, i % 3)
            self._tiles.append(b)

        self._save_btn = QPushButton("Auf Board speichern")
        self._save_btn.clicked.connect(self.save_to_board)
        self._discard_btn = QPushButton("Verwerfen")
        self._discard_btn.clicked.connect(self.discard)
        bottom = QHBoxLayout()
        bottom.addStretch(1)
        bottom.addWidget(self._discard_btn)
        bottom.addWidget(self._save_btn)

        self.leds_panel = LedPanel(self)

        self._layout = QVBoxLayout()
        self._layout.addLayout(top)
        self._layout.addLayout(grid)
        self._layout.addWidget(self.leds_panel)
        self._layout.addLayout(bottom)
        central = QWidget()
        central.setLayout(self._layout)
        self.setCentralWidget(central)

        self.connect_board()

    # --- Verbindung ---

    def show_error(self, text):
        QMessageBox.warning(self, "MacroBoard", text)

    def connect_board(self):
        if self.client is not None:
            self.client.close()
        self.client = self._finder()
        if self.client is None:
            self._status.setText("MacroBoard nicht gefunden – anstecken und „Neu suchen“")
            self._refresh()
            return
        cfg = self._call(self.client.get_config)
        if cfg is _FAILED:
            return
        self.saved = copy.deepcopy(cfg)
        if not self.dirty:  # ungespeicherte Änderungen überleben ein erneutes Verbinden
            self.config = cfg
        self._status.setText("Verbunden mit %s" % self.client.port)
        self._refresh()

    def _call(self, fn, *args):
        if self.client is None:
            return _FAILED
        try:
            return fn(*args)
        except ConnectionLost:
            self.client = None
            self._status.setText("Verbindung verloren – Board anstecken und „Neu suchen“")
            self._refresh()
        except BoardError as e:
            self.show_error(str(e))
        return _FAILED

    # --- Bearbeiten ---

    def set_key(self, i, entry):
        self.config["keys"][i] = entry
        self.dirty = True
        self._refresh()

    def _edit(self, i):
        d = KeyDialog(self.config["keys"][i], self)
        if d.exec():
            self.set_key(i, d.result_entry())
        d.deleteLater()

    def save_to_board(self):
        if self._call(self.client and self.client.set_config, self.config, True) is not _FAILED:
            self.saved = copy.deepcopy(self.config)
            self.dirty = False
            self._refresh()

    def discard(self):
        if self.saved is None:
            return
        self.config = copy.deepcopy(self.saved)
        self.dirty = False
        self._call(self.client and self.client.set_config, copy.deepcopy(self.saved), False)
        self._refresh()

    def send_preview(self, leds):
        self.config["leds"] = copy.deepcopy(leds)
        self.dirty = True
        self._call(self.client and self.client.set_config, {"leds": copy.deepcopy(leds)}, False)
        self._refresh()

    # --- Anzeige (auch für Tests) ---

    def status_text(self):
        return self._status.text()

    def tile_text(self, i):
        return self._tiles[i].text()

    def tiles_enabled(self):
        return self._tiles[0].isEnabled()

    def _refresh(self):
        ok = self.client is not None and self.config is not None
        for i, b in enumerate(self._tiles):
            b.setText(action_label(self.config["keys"][i]) if self.config else "—")
            b.setEnabled(ok)
        self._save_btn.setEnabled(ok)
        self._discard_btn.setEnabled(ok and self.dirty)
        self.leds_panel.setEnabled(ok)
        if self.config:
            self.leds_panel.load(self.config["leds"])
        self.setWindowTitle("MacroBoard" + (" *" if self.dirty else ""))

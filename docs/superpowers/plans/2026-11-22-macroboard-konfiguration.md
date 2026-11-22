# MacroBoard Konfiguration (Schritt 1) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Tastenbelegung (Kombinationen, Medientasten) und RGB-Effekte des MacroBoards per PC-App einstellbar, dauerhaft auf dem Board gespeichert, Board arbeitet ohne laufende App.

**Architecture:** Ein JSON-Zeilenprotokoll über den zweiten USB-CDC-Kanal ist der Vertrag. Die CircuitPython-Firmware besteht aus reinen, auf dem PC testbaren Modulen (`protocol.py`, `engine.py`, `leds.py`) plus `main.py` als Hardware-Verdrahtung. Die PySide6-App spricht nur das Protokoll; `tools/check_protocol.py` prüft jede Firmware gegen den Vertrag.

**Tech Stack:** CircuitPython 9.2.4 (de_DE) auf RP2040, adafruit_hid, neopixel; Python ≥ 3.12 (lokal 3.14), PySide6, pyserial, pytest.

**Spec:** `docs/superpowers/specs/2026-11-22-macroboard-konfiguration-design.md`

## Global Constraints

- Firmware-Module `protocol.py`, `engine.py`, `leds.py` laufen unverändert in CircuitPython 9.2.4 **und** CPython: keine `typing`-, `dataclasses`-, `copy`-, `enum`-Imports, keine Typ-Annotationen, `json.dumps/loads` ohne Keyword-Argumente, keine großen Literale (pystack).
- Hardware: Tasten GP1–GP9 (aktiv low, Pull-up), LEDs GP16 (9 Stück), I²C SDA GP12 / SCL GP13, Mux 0x70, Power-LED GP0. OLEDs optional (Board ohne Mux muss laufen).
- Protokoll: zweiter CDC-Kanal, UTF-8, eine JSON-Nachricht pro Zeile, `\n`, max. 2048 Bytes/Zeile, strikt Anfrage → eine Antwort.
- `hello`-Antwort exakt: `{"ok":true,"device":"macroboard","proto":1,"fw":"circuitpython-0.1","keys":9}`.
- Fehlerantwort: `{"ok":false,"error":"<Text>"}`; Board läuft weiter, alte Config bleibt.
- Codes sind HID-Usage-IDs: combo 1–8 Codes, je 4–231, keine Doppelten, max. 6 außerhalb 224–231; consumer 1–1023.
- `leds`: effect ∈ off/static/rainbow/breathe, brightness 0–255, speed 1–10, colors genau 9× [r,g,b] je 0–255, press_color [r,g,b] oder null.
- Unbekannte Felder werden angenommen und verworfen; unbekannter `type`/`effect`/`cmd` → Fehler.
- Speicher: `microcontroller.nvm`, `b"MB"` + Version `1` + Länge (2 Byte big endian) + JSON. Nur schreiben, wenn Bytes sich ändern.
- Kein systemweiter Tastatur-Hook in der App. UI-Texte Deutsch.

## Review Focus

- Frischer/fremder nvm-Inhalt (alles `0xFF`, alter Müll) → Standardbelegung, kein Absturz. Test in Task 1.
- Config ändert sich, während eine Taste gehalten wird → beim Loslassen werden die *damals* gedrückten Codes losgelassen, keine hängenden Tasten. Test in Task 3.
- Terminal schickt `\r\n`, mehrere Nachrichten in einem Paket oder eine Nachricht in Stücken → jede Zeile genau einmal verarbeitet. Test in Task 2.
- Board wird während laufender App abgesteckt oder startet neu (Auto-Reload) → App zeigt „nicht verbunden“, stürzt nicht ab, „Neu suchen“ findet es wieder. Test in Task 6.
- Port-Suche trifft auf fremde Geräte oder die REPL-Konsole des Boards (antwortet nicht/Müll) → wird nach Timeout übersprungen. Test in Task 6.

---

### Task 1: Config-Validierung, Standard, Speicherformat

**Files:**
- Create: `firmware/protocol.py`
- Create: `firmware/test_protocol.py`
- Create: `docs/protocol.md` (Abschnitt „Protokoll v1“ aus der Spec 1:1 übernehmen, ohne Firmware-/App-Teile)

**Interfaces:**
- Produces (in `protocol.py`):
  - `KEY_COUNT = 9`, `MAX_LINE = 2048`, `HELLO = {"ok": True, "device": "macroboard", "proto": 1, "fw": "circuitpython-0.1", "keys": 9}`
  - `default_config() -> dict` – frische Kopie: keys `[consumer 402, none, consumer 233, consumer 234, consumer 226, consumer 181, consumer 182, consumer 205, none]`, leds `{"effect":"rainbow","brightness":77,"speed":5,"colors":[[255,255,255]]*9,"press_color":[255,255,255]}`
  - `validate_keys(obj) -> list` – normalisierte Liste (nur v1-Felder), wirft `ValueError(text)`
  - `validate_leds(obj) -> dict` – normalisiert, wirft `ValueError(text)`
  - `merge_config(current: dict, incoming: dict) -> dict` – neue vollständige Config; fehlendes `keys`/`leds` bleibt aus `current`; wirft `ValueError`
  - `pack(config: dict) -> bytes`, `unpack(data: bytes) -> dict` (bei falschem Kopf/Version/Länge/JSON/Validierung → `default_config()`)

- [ ] **Step 1: Write the failing tests** in `firmware/test_protocol.py` (pytest-Funktionen mit `assert`; Hilfsfunktion `raises(fn, *a)` statt `pytest.raises`, damit die Datei auch ohne pytest läuft und am Ende `if __name__ == "__main__":` alle `test_*` aufruft):
  - `test_default_valid`: `validate_keys(default_config()["keys"])` und `validate_leds(...)` gehen durch; `default_config() is not default_config()`; Ändern einer Kopie ändert die nächste nicht.
  - `test_combo_rules`: ok `[224,225,16]`; Fehler bei `[]`, 9 Codes, `[3]`, `[232]`, `[4,4]`, 7 Nicht-Modifier; ok bei 6 Nicht-Modifier + 2 Modifier.
  - `test_consumer_rules`: ok 1 und 1023; Fehler 0, 1024, `"233"`, `True`.
  - `test_keys_count_and_type`: Fehler bei 8 Einträgen, bei `{"type":"macro"}`, bei Nicht-Liste.
  - `test_unknown_fields_dropped`: `{"type":"combo","codes":[4],"label":"x"}` → `{"type":"combo","codes":[4]}`; `merge_config(d, {"foo":1})` enthält kein `foo`.
  - `test_leds_rules`: Fehler bei effect `"blink"`, brightness 256/-1, speed 0/11, 8 colors, Farbe `[256,0,0]`, `[1,2]`; ok bei press_color `None`.
  - `test_merge_partial`: nur `leds` → keys unverändert; nur `keys` → leds unverändert; ungültig → `ValueError`, `current` unverändert.
  - `test_pack_roundtrip`: `unpack(pack(c)) == c`; `pack(c)[:3] == b"MB\x01"`.
  - `test_unpack_garbage`: `b"\xff"*4096`, `b""`, `b"MB\x01\x00\x05{bad"`, `b"MB\x02"+...`, gültiger Kopf mit ungültiger Config → alle `== default_config()`.
  - Bool ist kein int: `True` als Code/Farbwert → Fehler.

- [ ] **Step 2: Run** `python -m pytest firmware/test_protocol.py -q` → FAIL (ImportError).
- [ ] **Step 3: Implement** die Interfaces in `firmware/protocol.py` (Global Constraints beachten; Ganzzahl-Prüfung via `type(x) is int`).
- [ ] **Step 4: Run** `python -m pytest firmware/test_protocol.py -q` und `python firmware/test_protocol.py` → beide grün.
- [ ] **Step 5: Commit** `git add firmware/protocol.py firmware/test_protocol.py docs/protocol.md && git commit -m "firmware: Config-Validierung und Speicherformat"`

### Task 2: Zeilenpuffer und Befehlsverarbeitung

**Files:**
- Modify: `firmware/protocol.py`
- Modify: `firmware/test_protocol.py`

**Interfaces:**
- Consumes: Task 1.
- Produces:
  - `class LineBuffer`: `feed(data: bytes) -> list` – vollständige Zeilen als `bytes` ohne `\r\n`; leere Zeilen werden verworfen; Zeile > `MAX_LINE` ohne `\n` → Element `LineBuffer.TOO_LONG` (Sentinel-Objekt) einmal, Rest bis zum nächsten `\n` verworfen.
  - `handle_line(line: bytes, config: dict) -> tuple` → `(response: bytes, new_config: dict | None, save: bool)`; `response` ist JSON + `b"\n"`. `new_config` nur bei erfolgreichem `set_config`. `save` = Feld `save` (Standard `True`, muss bool sein).
  - `error_response(text: str) -> bytes`

- [ ] **Step 1: Write the failing tests:**
  - `test_linebuffer_split`: `feed(b'{"a"')==[]`, `feed(b':1}\n{"b":2}\r\n\n')==[b'{"a":1}', b'{"b":2}']`.
  - `test_linebuffer_too_long`: `feed(b"x"*2049)` → `[TOO_LONG]`; `feed(b"yyy\n{}\n")` → `[b"{}"]`.
  - `test_hello`: Antwort parst zu `HELLO`, endet mit `b"\n"`, `new_config is None`.
  - `test_get_config`: `{"ok":true,"config":config}`.
  - `test_set_config_ok`: neue Config zurück, `save is True`; mit `"save":false` → `save is False`; nur `leds` → keys unverändert.
  - `test_errors`: `b"{bad"`, `b"[]"`, `b'{"cmd":"nope"}'`, `b'{"cmd":"set_config"}'` (config fehlt), `b'{"cmd":"set_config","config":{"keys":[]}}'`, `save:"ja"`, ungültiges UTF-8 `b"\xff\n"` → jeweils `ok:false` mit nicht-leerem `error`, `new_config is None`.
- [ ] **Step 2: Run** `python -m pytest firmware/test_protocol.py -q` → neue Tests FAIL.
- [ ] **Step 3: Implement** `LineBuffer`, `handle_line`, `error_response` in `firmware/protocol.py`.
- [ ] **Step 4: Run** `python -m pytest firmware/test_protocol.py -q` → PASS.
- [ ] **Step 5: Commit** `git commit -am "firmware: Protokoll-Befehle und Zeilenpuffer"`

### Task 3: Tasten-Engine

**Files:**
- Create: `firmware/engine.py`
- Create: `firmware/test_engine.py`

**Interfaces:**
- Consumes: Config-Einträge aus Task 1.
- Produces: `class KeyEngine`:
  - `KeyEngine()`; `set_keys(keys: list)` (normalisierte Liste)
  - `down(i: int) -> tuple` → `(kbd_press: list, consumer_press: int | None)` – nur Codes, deren Zähler von 0 auf 1 geht
  - `up(i: int) -> tuple` → `(kbd_release: list, consumer_release: int | None)` – Codes, die *bei `down(i)`* gemerkt wurden und deren Zähler auf 0 fällt; `up` ohne vorheriges `down` → `([], None)`

- [ ] **Step 1: Write the failing tests** in `firmware/test_engine.py`:
  - `test_combo`: `down(0)` → `([224,225,16], None)`, `up(0)` → `([224,225,16], None)`.
  - `test_consumer`: → `([], 233)` / `([], 233)`.
  - `test_none`: → `([], None)` beide.
  - `test_shared_modifier`: Taste 0 `[224,4]`, Taste 1 `[224,5]`: `down(0)`→`[224,4]`, `down(1)`→`[5]`, `up(0)`→`[4]`, `up(1)`→`[224,5]`.
  - `test_config_change_while_held`: `down(0)` mit `[224,4]`, dann `set_keys` mit Taste 0 = consumer 233, `up(0)` → `([224,4], None)`.
  - `test_up_without_down`: `([], None)`.
- [ ] **Step 2: Run** `python -m pytest firmware/test_engine.py -q` → FAIL.
- [ ] **Step 3: Implement** `firmware/engine.py` (Zähler-Dict pro Code, getrennt für Tastatur und Consumer; gemerkte Codes pro Taste).
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `git add firmware/engine.py firmware/test_engine.py && git commit -m "firmware: Tasten-Engine mit Zählern pro Code"`

### Task 4: LED-Effekte

**Files:**
- Create: `firmware/leds.py`
- Create: `firmware/test_leds.py`

**Interfaces:**
- Produces: `frame(leds: dict, t: float, pressed: list) -> list` – 9 Tupel `(r,g,b)` 0–255, **ohne** Helligkeit (die setzt `main.py` über `pixels.brightness = leds["brightness"]/255`). `wheel(pos: int) -> tuple` (aus heutigem `main.py` übernommen).
  - off → alles `(0,0,0)`; static → `colors[i]`; rainbow → `wheel((i*256//9 + int(t*speed*20)) & 255)`; breathe → `colors[i]` × `(1-cos(2π·t·speed/12))/2`.
  - `pressed[i]` und `press_color` nicht `None` → Pixel i = `press_color` (gilt für alle Effekte, auch off).

- [ ] **Step 1: Write the failing tests:** off/static/press_color-Vorrang/press_color None; rainbow bei t=0 == `[wheel(i*256//9) …]` und ändert sich zwischen t=0 und t=0.1 bei speed 5; breathe bei t=0 alles `(0,0,0)`, bei t=6/speed == `colors`; alle Werte `int` in 0–255.
- [ ] **Step 2: Run** `python -m pytest firmware/test_leds.py -q` → FAIL.
- [ ] **Step 3: Implement** `firmware/leds.py` (`math.cos`).
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `git add firmware/leds.py firmware/test_leds.py && git commit -m "firmware: LED-Effekte"`

### Task 5: main.py verdrahten und auf dem Board prüfen

**Files:**
- Modify: `firmware/main.py` (neu aufbauen; OLED-Teil aus der jetzigen Datei unverändert übernehmen)

**Interfaces:**
- Consumes: `protocol` (LineBuffer, handle_line, error_response, pack, unpack, default_config), `engine.KeyEngine`, `leds.frame`.

- [ ] **Step 1: Rewrite `firmware/main.py`:** Start: `config = protocol.unpack(bytes(microcontroller.nvm[0:2048]))`. `usb_cdc.data.timeout = 0`; pro Schleife `data.read(data.in_waiting)` → `LineBuffer.feed` → je Zeile `handle_line` (bei `TOO_LONG` → `error_response("line too long")`) → Antwort schreiben; bei `new_config`: übernehmen, `engine.set_keys`, `pixels.brightness` setzen; bei `save`: `b = pack(config)`, nur wenn `bytes(nvm[0:len(b)]) != b` → `nvm[0:len(b)] = b`. Tasten: Flanke erkennen → `engine.down/up` → `keyboard.press(*codes)` / `keyboard.release(*codes)` / `consumer.press(code)` / `consumer.release()`. LEDs: `pixels[:] = frame(config["leds"], time.monotonic(), pressed)` + `show()`, höchstens alle 20 ms. OLED-Invertierung wie bisher. `usb_cdc.data is None` (ohne boot.py-Reset) → Protokoll überspringen, Rest läuft. Entfernt: `open_windows_app`, alte Textbefehle, Long-Press-Logik.
- [ ] **Step 2: Deploy:** `firmware/*.py` (main, protocol, engine, leds) auf das CIRCUITPY-Laufwerk kopieren (nicht die `test_*.py`), Hashes vergleichen.
- [ ] **Step 3: Verify Konsole:** Konsole (erster COM-Port) lesen, Strg-C/Strg-D → keine Traceback-Ausgabe, „OLEDs übersprungen“ auf dem Board ohne OLEDs.
- [ ] **Step 4: Verify Datenkanal von Hand:** auf dem zweiten COM-Port `{"cmd":"hello"}\n` senden → exakt die `HELLO`-Antwort.
- [ ] **Step 5: Manuell durch Tom:** Taste 3 halten → Windows-Lautstärke steigt wiederholt? Ergebnis notieren. Falls **nein**: in `main.py` für gehaltene Consumer-Tasten nach 0,5 s alle 0,1 s `consumer.release(); consumer.press(code)` (kein Protokoll-Change), erneut deployen und prüfen.
- [ ] **Step 6: Commit** `git commit -am "firmware: main.py auf Protokoll v1 umgebaut"`

### Task 6: Board-Client und Prüfskript

**Files:**
- Create: `app/requirements.txt` (`PySide6>=6.6`, `pyserial>=3.5`)
- Create: `app/macroboard_app/__init__.py` (leer)
- Create: `app/macroboard_app/client.py`
- Create: `app/test_client.py`
- Create: `tools/check_protocol.py`

**Interfaces:**
- Produces (in `client.py`):
  - `class BoardError(Exception)` – Board hat `ok:false` geantwortet (Text = `error`)
  - `class ConnectionLost(Exception)` – Timeout, Port weg, kaputte Antwort
  - `class BoardClient`: `__init__(self, port: str, serial_factory=serial.Serial)`, `request(msg: dict, timeout: float = 1.0) -> dict`, `send_raw(line: bytes, timeout: float = 1.0) -> dict` (schickt `line` unverändert, liest eine Antwortzeile; Basis von `request`), `hello() -> dict`, `get_config() -> dict`, `set_config(config: dict, save: bool = True) -> None`, `close()`, Attribut `port: str`
  - `find_board(serial_factory=serial.Serial, ports=None) -> BoardClient | None` – `ports` Standard: `serial.tools.list_ports.comports()`-Gerätenamen; je Port `hello` mit 0,5 s Timeout; erster mit `device == "macroboard"` gewinnt; alle Fehler pro Port schlucken.

- [ ] **Step 1: Write the failing tests** in `app/test_client.py` mit einer `FakeSerial`-Klasse (Konstruktor `(port, baudrate, timeout)`, `write`, `readline`, `close`; liefert vorbereitete Antwortzeilen oder wirft `serial.SerialException`):
  - `test_request_ok`: schreibt `json + "\n"`, gibt dict zurück.
  - `test_board_error`: Antwort `ok:false` → `BoardError("x")`.
  - `test_timeout_and_unplug`: leere `readline` → `ConnectionLost`; `write` wirft `SerialException` → `ConnectionLost`.
  - `test_garbage_reply`: `b"Traceback...\n"` → `ConnectionLost`.
  - `test_find_board_skips`: Ports `["COM1","COM13","COM14"]`: COM1 wirft beim Öffnen, COM13 antwortet nichts, COM14 antwortet HELLO → Client auf COM14; keiner antwortet → `None`.
- [ ] **Step 2: Run** `python -m pytest app -q` → FAIL.
- [ ] **Step 3: Implement** `client.py`.
- [ ] **Step 4: Run** `python -m pytest app -q` → PASS.
- [ ] **Step 5: Implement `tools/check_protocol.py [--port P]`:** fügt `app/` per `sys.path` ein, nutzt `BoardClient`/`find_board`; Prüfungen wie in der Spec, Abschnitt „Prüfskript“ (inkl. `save:false`, Teil-Config nur `leds`, unbekannte Felder werden verworfen, alle ungültigen Eingaben → `ok:false` und danach `hello` noch ok); Rohzeilen (kaputtes JSON, zu lange Zeile 3000 Bytes) über `client.send_raw`; stellt Original-Config wieder her (`save:true`); Ausgabe je Prüfung `OK`/`FEHLER`, Exit-Code 1 bei Fehler; am Ende Hinweis „Board abstecken/anstecken und erneut mit --persist-check starten“, `--persist-check` vergleicht `get_config` mit einer zuvor gesetzten Marker-Config (Taste 9 = combo `[104]` = F13), danach Original zurück.
- [ ] **Step 6: Run gegen das Board:** `python tools/check_protocol.py` → alle `OK`, Exit 0. Persistenz-Ablauf mit Tom durchführen → `OK`.
- [ ] **Step 7: Commit** `git add app tools && git commit -m "Board-Client und Protokoll-Prüfskript"`

### Task 7: Tastentabellen und Beschriftung

**Files:**
- Create: `app/macroboard_app/keymap.py`
- Create: `app/test_keymap.py`

**Interfaces:**
- Produces:
  - `KEYS: dict[int, str]` – HID 0x04–0x73 (A–Z, 1–0, Enter, Esc, Backspace, Tab, Space, Satzzeichen, F1–F24, Druck/Rollen/Pause, Einfg/Pos1/BildAuf/Entf/Ende/BildAb, Pfeile, Num-Block) → US-Name; `MODIFIERS: dict[int, str]` 224–231 („Strg links“, „Shift links“, „Alt links“, „Win links“, … „AltGr“ für 230).
  - `CONSUMER: dict[int, str]` = `{233:"Lauter",234:"Leiser",226:"Stumm",205:"Play/Pause",181:"Weiter",182:"Zurück",402:"Rechner"}`
  - `scancode_to_hid(scancode: int, platform: str) -> int | None` – `platform` `"win32"` (Qt `nativeScanCode()`: Set-1-Code, erweiterte Tasten als `0x100 | code` bzw. `0xE000 | code` – beide akzeptieren) oder `"linux"` (X11/Wayland-Keycode = evdev + 8).
  - `key_label(code: int) -> str` – unter Windows lokalisierter Name via `ctypes` `MapVirtualKeyW`/`GetKeyNameTextW` aus dem Scancode, sonst `KEYS`/`MODIFIERS`-Name; unbekannt → `f"0x{code:02X}"`.
  - `action_label(entry: dict) -> str` – combo: Modifier zuerst, mit `+` verbunden, links/rechts nur anzeigen, wenn beide Seiten vorkommen könnten (einfach: „Strg“ für 224 und 228); consumer: `CONSUMER`-Name oder `"Medien 0x…"`; none: `"—"`.

- [ ] **Step 1: Write the failing tests:** `scancode_to_hid(0x1E,"win32")==4` (A), `(0x1D,"win32")==224`, `(0x11D,"win32")==228` und `(0xE01D,"win32")==228`, `(0x15B,"win32")==227` (Win links), `(38,"linux")==4` (A: evdev 30 + 8), `(37,"linux")==224`, unbekannt → `None`; `action_label({"type":"combo","codes":[224,225,16]})` beginnt mit Strg und enthält `"+"` zweimal; `action_label({"type":"consumer","code":233})=="Lauter"`; `action_label({"type":"none"})=="—"`; jeder Wert aus `KEYS`/`MODIFIERS` ist mit beiden Plattformen erreichbar, außer F13–F24 (Rundreise-Test über die Tabellen).
- [ ] **Step 2: Run** `python -m pytest app/test_keymap.py -q` → FAIL.
- [ ] **Step 3: Implement** `keymap.py` (Tabellen nach USB HID Usage Tables, Kapitel 10, und Linux `input-event-codes.h`).
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `git add app/macroboard_app/keymap.py app/test_keymap.py && git commit -m "app: Tastentabellen und Beschriftung"`

### Task 8: Hauptfenster und Tasten-Dialog

**Files:**
- Create: `app/macroboard_app/__main__.py` (`QApplication`, `MainWindow` zeigen)
- Create: `app/macroboard_app/ui.py`
- Create: `app/README.md`

**Interfaces:**
- Consumes: `client.find_board/BoardClient/BoardError/ConnectionLost`, `keymap.action_label/scancode_to_hid/KEYS/MODIFIERS/CONSUMER`.
- Produces: `class MainWindow(QMainWindow)` mit Attributen `config: dict | None`, `client: BoardClient | None`, `dirty: bool`, Methoden `connect_board()`, `save_to_board()`, `discard()`, `send_preview(leds: dict)` (für Task 9); `class KeyDialog(QDialog)`: `KeyDialog(entry: dict, parent)`, `.result_entry() -> dict`.

- [ ] **Step 1: Implement `ui.py`:** Statuszeile („Verbunden mit COM14“ / „MacroBoard nicht gefunden“) + Button „Neu suchen“; 3×3-Raster aus `QPushButton`s mit `action_label`; Klick → `KeyDialog`. Dialog: Radiobuttons Kombination/Medientaste/Nichts; Kombination: Button „Aufnehmen“ (fängt `keyPressEvent` im Dialog, sammelt `nativeScanCode()` gedrückter Tasten bis alle losgelassen, übersetzt mit `scancode_to_hid(..., sys.platform)`), daneben manueller Editor (Häkchen Strg/Shift/Alt/Win links+rechts, `QComboBox` mit allen `KEYS` inkl. F13–F24, Button „Hinzufügen“); Vorschau-Label; Validierung wie Spec (max. 6 Nicht-Modifier, 8 gesamt). Buttons „Auf Board speichern“ (→ `set_config(config, True)`, `dirty=False`) und „Verwerfen“ (→ `get_config` und als Vorschau zurück); Fenstertitel mit `*` wenn `dirty`. Jede `ConnectionLost` → `client=None`, Status „Verbindung verloren“, Bedienelemente aus; `BoardError` → `QMessageBox` mit Text.
- [ ] **Step 2: Write `app/README.md`:** Installation (`pip install -r app/requirements.txt`), Start (`cd app && python -m macroboard_app`), Linux: Benutzer in Gruppe `dialout` (Debian/Ubuntu) bzw. `uucp` (Arch), neu anmelden; Prüfskript-Aufruf.
- [ ] **Step 3: Verify (Tom + Agent):** App starten → verbindet, zeigt Standardbelegung. Taste 2 auf Strg+Shift+Esc aufnehmen, speichern → Taste 2 am Board öffnet Task-Manager. Taste 9 manuell auf Win+D → Desktop wird gezeigt. Board abstecken → Status „Verbindung verloren“, kein Absturz; anstecken, „Neu suchen“ → Config wieder da (Persistenz). `python -m pytest firmware app -q` → PASS.
- [ ] **Step 4: Commit** `git add app && git commit -m "app: Hauptfenster und Tasten-Dialog"`

### Task 9: Beleuchtungsbereich mit Live-Vorschau

**Files:**
- Modify: `app/macroboard_app/ui.py`

**Interfaces:**
- Consumes: `MainWindow.send_preview(leds)`, `MainWindow.config`, `dirty`.

- [ ] **Step 1: Implement** Gruppe „Beleuchtung“ im Hauptfenster: `QComboBox` Effekt (Aus/Statisch/Regenbogen/Atmen ↔ off/static/rainbow/breathe), Slider Helligkeit 0–255, Slider Tempo 1–10, 9 Farbfelder im 3×3-Raster (Klick → `QColorDialog`), Farbe beim Drücken + Häkchen „keine“. Jede Änderung: `config["leds"]` anpassen, `dirty=True`, Vorschau über einen `QTimer` (Single-Shot, 100 ms) gedrosselt → `set_config({"leds": ...}, save=False)`.
- [ ] **Step 2: Verify (Tom):** Effekt auf Statisch, Taste 1 rot → Board sofort rot; Helligkeitsregler ziehen → Board folgt flüssig ohne Fehler; Board ab-/anstecken ohne Speichern → alte LEDs zurück; mit Speichern → neue LEDs bleiben. Konsole des Boards zeigt keine Tracebacks.
- [ ] **Step 3: Run** `python -m pytest firmware app -q` und `python tools/check_protocol.py` → PASS / alle OK.
- [ ] **Step 4: Commit** `git commit -am "app: Beleuchtung mit Live-Vorschau"`

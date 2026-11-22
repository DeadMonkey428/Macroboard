# MacroBoard: Tastenbelegung per PC-App (Schritt 1)

Stand: 2026-11-22

## Absicht

Das MacroBoard (RP2040/Pi Pico, 9 Tasten, 9 SK6812-LEDs, optional bis zu 5 OLEDs am TCA9548A) soll flexibel belegbar werden. Statt Aktionen fest im Code zu haben, stellt man in einer PC-App (Windows, später Linux) pro Taste ein, was sie tut. Das Board speichert die Belegung dauerhaft und führt sie selbstständig aus: **die App muss im Betrieb nicht laufen.**

Langfristig kommen Funktionen dazu, die nur der PC kann (Soundboard: Sounds auf Windows abspielen, Makros). Darum ist die Grundidee:

> **Der Vertrag zwischen App und Board ist das Protokoll, nicht die Firmware.**

Die Firmware entsteht jetzt in CircuitPython (schnell nutzbar, bestehender LED/OLED-Code bleibt). Eine spätere Firmware in Rust oder C++ ersetzt sie, indem sie dasselbe Protokoll erfüllt und dasselbe Prüfskript besteht. An der App ändert sich dann nichts.

## Ziele (Schritt 1)

- Pro Taste eine **Tastenkombination** (z. B. Strg+Shift+M) oder eine **Medientaste** (Lauter, Leiser, Stumm, Play/Pause, Weiter, Zurück, Rechner) einstellbar, oder „nichts“.
- PC-App (Windows, unter Linux lauffähig) mit 3×3-Raster der Tasten: Belegung vom Board laden, ändern, aufs Board speichern.
- Kombination in der App per **Aufnehmen** festlegen (auf der PC-Tastatur drücken), damit das Tastaturlayout (z. B. Schweiz) stimmt.
- **RGB-Effekte in der App einstellbar:** Effekt (aus / statisch / Regenbogen / Atmen), Helligkeit, Geschwindigkeit, Farbe pro Taste (für statisch/Atmen), Farbe beim Drücken. Änderungen sieht man sofort auf dem Board (Vorschau), gespeichert wird erst auf Knopfdruck.
- Belegung und LED-Einstellungen überleben Abstecken/Neustart.
- Protokoll dokumentiert in `docs/protocol.md`, Prüfskript `tools/check_protocol.py` testet jede Firmware gegen das Protokoll.
- Bestehendes bleibt: Regenbogen-LEDs, Taste leuchtet weiß beim Drücken, OLEDs optional mit festen Icons.

## Nicht-Ziele (Schritt 1)

- Soundboard, Programme starten, Text-Makros, Tastenfolgen, mehrere Ebenen/Profile.
- Weitere LED-Effekte über die vier oben hinaus, Effekte pro Taste unterschiedlich, LED-Reaktion auf PC-Ereignisse. Die alten Textbefehle `SET_ACTION`/`SET_LED_MODE` entfallen.
- OLED-Icons konfigurieren. Hinweis: Die Icons bleiben fest auf Taste 1–5 und passen nach Umbelegung ggf. nicht mehr.
- Installer/EXE für die App (Start aus dem Quellcode genügt vorerst).
- Rust/C++-Firmware.

## Anti-Ziele

- Board funktioniert nur, wenn die App läuft.
- Protokoll hängt an CircuitPython-Besonderheiten (z. B. Namen aus `adafruit_hid`), sodass eine Rust-Firmware es nicht 1:1 erfüllen kann.
- Eine kaputte/leere gespeicherte Belegung legt das Board lahm.

## Randbedingungen

- Hardware: Tasten GP1–GP9 (aktiv low, interner Pull-up), LEDs GP16, I²C SDA GP12 / SCL GP13, Mux 0x70, Power-LED GP0. Zweites Board ohne OLED/Mux muss laufen.
- CircuitPython 9.2.4 (de_DE). `boot.py` aktiviert bereits `usb_cdc` mit Konsole + Datenkanal.
- `pystack` ist knapp: keine großen Literale im Code (siehe `icons.py`, jetzt `bytes`).
- Das CIRCUITPY-Laufwerk ist für den Code schreibgeschützt, solange USB es eingebunden hat → Belegung **nicht** als Datei speichern, sondern in `microcontroller.nvm` (4 KB).

## Ansätze (betrachtet)

| Ansatz | Vorteil | Nachteil |
|---|---|---|
| A: CircuitPython umbauen | schnell, bestehender Code bleibt | langsamer, mehr RAM (für 9 Tasten egal) |
| B: Neue Firmware Rust/C++ | schnell, robust | viel Arbeit, bevor Schritt 1 nutzbar ist |
| C: QMK + Vial | Konfig-App fertig | OLEDs am Mux und eigene App (Soundboard) passen schlecht |

**Gewählt: A + B kombiniert.** Protokoll zuerst festlegen, CircuitPython-Firmware jetzt, Rust später optional als Austausch hinter demselben Protokoll.

## Protokoll v1 (der Vertrag)

**Transport:** USB-CDC, der *zweite* serielle Kanal (Datenkanal; bei CircuitPython der zweite COM-Port). UTF-8, eine JSON-Nachricht pro Zeile, Zeilenende `\n`. Max. 2048 Bytes pro Zeile (volle Config mit LEDs ≈ 600 Bytes). Strikt Anfrage → genau eine Antwort, in Reihenfolge.

**Board finden:** Die App öffnet jeden seriellen Port, sendet `hello` und nimmt den, der mit `"device":"macroboard"` antwortet (Timeout ~500 ms pro Port). Kein Verlass auf VID/PID, damit eine spätere Rust-Firmware mit eigener USB-ID auch gefunden wird.

**Codes sind HID-Usage-IDs (Zahlen), keine Namen.** Tastatur: HID Usage Page 0x07 (z. B. `4` = A, `224` = linkes Strg, `225` = linkes Shift, `227` = linke Win-Taste). Medien: Consumer Page 0x0C (z. B. `233` Lauter, `234` Leiser, `226` Stumm, `205` Play/Pause, `181` Weiter, `182` Zurück, `402` Rechner). Anzeigenamen sind Sache der App.

### Befehle

| Anfrage | Antwort |
|---|---|
| `{"cmd":"hello"}` | `{"ok":true,"device":"macroboard","proto":1,"fw":"circuitpython-0.1","keys":9}` |
| `{"cmd":"get_config"}` | `{"ok":true,"config":<Config>}` |
| `{"cmd":"set_config","config":<Config>,"save":true}` | `{"ok":true}`; Board prüft und übernimmt sofort. Mit `"save":true` (Standard, wenn das Feld fehlt) auch dauerhaft speichern; mit `"save":false` nur bis zum nächsten Neustart (Live-Vorschau, schont den Flash) |

Fehler: `{"ok":false,"error":"<Text>"}`. Unbekannter Befehl, ungültiges JSON, zu lange Zeile und ungültige Config → Fehlerantwort, Board läuft weiter, alte Belegung bleibt.

### Config

```json
{"keys": [
  {"type": "combo",    "codes": [224, 225, 16]},
  {"type": "consumer", "code": 233},
  {"type": "none"},
  ...genau 9 Einträge, Index 0 = KEY-1 (oben links), zeilenweise
],
 "leds": {
  "effect": "rainbow",
  "brightness": 77,
  "speed": 5,
  "colors": [[255,0,0], [0,255,0], ...genau 9],
  "press_color": [255,255,255]
 }
}
```

Regeln:
- `leds.effect`: `"off"` | `"static"` (jede Taste in ihrer Farbe aus `colors`) | `"rainbow"` (wie heute) | `"breathe"` (Farben aus `colors`, Helligkeit pulsiert).
- `leds.brightness`: 0–255 (Gesamthelligkeit). `leds.speed`: 1–10 (für rainbow/breathe; 5 ≈ heutiges Tempo).
- `leds.colors`: genau 9 Einträge `[r,g,b]`, je 0–255. `leds.press_color`: `[r,g,b]` oder `null` (= beim Drücken nichts ändern).
- `leds` fehlt in `set_config` → LED-Einstellungen bleiben unverändert. Fehlt `keys` → Belegung bleibt unverändert. So kann die App LED-Vorschau senden, ohne die Belegung mitzuschicken.
- `combo.codes`: 1–8 Einträge, jeder 4–231 (0x04–0xE7), ohne Doppelte. Höchstens 6 davon außerhalb 224–231 (Modifier).
- `consumer.code`: 1–1023.
- Unbekannte Felder (in Einträgen, in `leds`, auf oberster Ebene) werden angenommen und **verworfen**: `get_config` liefert nur die Felder aus v1 zurück. Unbekannter `type` oder `effect` → Fehler. (Entscheidung beim Entwurf; das Prüfskript testet es.)

### Verhalten beim Tastendruck

- Taste runter → alle Codes in Listenreihenfolge drücken; Taste hoch → alle loslassen. Halten = gehalten (Wiederholung macht das Betriebssystem). Gilt für `combo` und `consumer`.
- Halten zwei Tasten denselben Code (z. B. beide Strg), wird er erst losgelassen, wenn die letzte dieser Tasten losgelassen ist (Zähler pro Code).
- Das ersetzt die bisherige Logik „Aktion beim Loslassen“ und die eigene Wiederholung bei langem Druck. (Prüfen in der Umsetzung: Wiederholt Windows Lauter/Leiser beim Halten selbst? Falls nicht: Wiederholung für `consumer` in der Firmware nachrüsten, ohne Protokolländerung.)

### Für später reserviert (nicht in v1 umsetzen)

- Ereignisse vom Board an die App, z. B. `{"event":"key","key":3,"down":true}` für Soundboard und Makros. Nachrichten mit `event` statt `ok` sind Ereignisse; die App muss in v1 keine erwarten.

## Firmware (CircuitPython)

- `firmware/protocol.py`: reine Logik ohne Hardware-Importe. Zeile rein, Antwort raus, Config prüfen, Config ↔ Bytes für den Speicher. **In normalem Python auf dem PC testbar** (`firmware/test_protocol.py`, einfache `assert`s).
- `firmware/main.py`: Hardware (Tasten, LEDs, OLEDs, HID), liest den Datenkanal ohne Blockieren (eigener Zeilenpuffer, `timeout=0`), ruft `protocol.py`.
- Speicher in `microcontroller.nvm`: `b"MB"` + Version (1 Byte) + Länge (2 Bytes, big endian) + Config als JSON. Fehlt der Kopf oder ist das JSON ungültig → Standardbelegung. Das Speicherformat gehört zur Firmware, nicht zum Vertrag.
- Standardbelegung = heutige Belegung, soweit abbildbar: 1 Rechner (Consumer 402), 2 nichts (war Notepad), 3 Lauter, 4 Leiser, 5 Stumm, 6 Weiter, 7 Zurück, 8 Play/Pause, 9 nichts (war Paint).
- `set_config` mit `"save":true` schreibt den Flash nur, wenn sich die gespeicherten Bytes ändern.
- Standard-LEDs = heutiges Verhalten: Regenbogen, Helligkeit 77 (≈ 0.3), Tempo 5, Drückfarbe Weiß, `colors` alle Weiß.
- Effekte laufen ohne Blockieren in der Hauptschleife (wie der heutige Regenbogen), Tastenabfrage hat Vorrang.
- OLED-Teil unverändert optional (wie jetzt).

## App

- Python 3.12, PySide6 (Qt), pyserial. Ordner `app/`, Start mit `python -m macroboard_app` o. ä.
- Ein Fenster: Statuszeile (verbunden mit COMx / nicht gefunden, „Neu suchen“), 3×3-Raster wie das Board. Jede Kachel zeigt die Belegung lesbar („Strg+Shift+M“, „Lauter“, „—“).
- Klick auf Kachel → Dialog: Art wählen (Kombination / Medientaste / nichts).
  - Kombination: Feld „Aufnehmen“ → nächste Tastenkombination der PC-Tastatur wird erfasst, **über den Scancode** (physische Position) in HID-Codes übersetzt, Anzeige mit dem Layout des PCs.
  - Daneben immer ein **manueller Editor**: Häkchen für Strg / Shift / Alt / Win (links/rechts) plus Auswahlliste aller Tasten (inkl. F13–F24). Damit lassen sich auch Kombinationen einstellen, die das Betriebssystem beim Aufnehmen abfängt (Win+D, Win+Shift+S, Alt+Tab …). Keine systemweiten Tastatur-Hooks (Entscheidung beim Entwurf: hält die App plattformneutral).
  - Medientaste: Auswahlliste der Consumer-Codes oben.
- Bereich „Beleuchtung“: Effekt-Auswahl, Regler Helligkeit und Tempo, Farbwähler pro Taste (Klick auf Kachel im LED-Modus oder eigene Farbfelder), Farbe beim Drücken (inkl. „keine“). Jede Änderung geht sofort als `set_config` mit nur `leds` und `"save":false` ans Board (gedrosselt, höchstens ~10 pro Sekunde).
- Belegung ändern passiert lokal; Button „Auf Board speichern“ schickt die ganze Config mit `"save":true`. Beim Verbinden automatisch `get_config`. Ungespeicherte Änderungen werden angezeigt; „Verwerfen“ lädt die Config vom Board neu und schickt sie als Vorschau zurück.
- Linux: Benutzer braucht Zugriff auf den seriellen Port (Gruppe `dialout`/`uucp`); in der README erwähnen.

## Prüfskript

`tools/check_protocol.py [--port COMx]`: findet das Board per `hello` (oder nimmt den Port), prüft `hello`-Felder, liest die Config, schreibt eine Test-Config und liest sie zurück, prüft `"save":false` und Teil-Configs (nur `leds`), schickt ungültige Eingaben (kaputtes JSON, unbekannter Befehl, 8 Einträge, Code 300, unbekannter Typ, unbekannter Effekt, Farbe 256) und erwartet jeweils `ok:false` bei weiterlaufendem Board, stellt am Ende die ursprüngliche Config wieder her. Dauerhaftes Speichern über einen Neustart prüft man von Hand (Anleitung im Skript-Ausgabetext).

## Ablage

```
docs/protocol.md            Protokoll v1 (aus diesem Dokument übernommen)
firmware/                   CircuitPython (bestehend, umgebaut)
app/                        PC-App
tools/check_protocol.py     Prüfskript
```

## Dem Umsetzer überlassen

- Genaue Struktur von App-Code und Dialogen, Aussehen im Rahmen oben.
- Tabelle Scancode → HID-Usage (Windows-Scancode-Set 1, Linux evdev) und Anzeigenamen.
- Wie der nicht blockierende Zeilenpuffer in CircuitPython genau gebaut ist.

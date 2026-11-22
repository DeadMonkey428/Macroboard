# MacroBoard Protokoll v3

Vertrag zwischen PC-App und Board-Firmware. Jede Firmware muss `tools/check_protocol.py` bestehen.


**Transport:** USB-CDC, der *zweite* serielle Kanal (Datenkanal; bei CircuitPython der zweite COM-Port). UTF-8, eine JSON-Nachricht pro Zeile, Zeilenende `\n`. Max. 2048 Bytes pro Zeile (volle Config mit LEDs ≈ 600 Bytes). Strikt Anfrage → genau eine Antwort, in Reihenfolge.

**Board finden:** Die App öffnet jeden seriellen Port, sendet `hello` und nimmt den, der mit `"device":"macroboard"` antwortet (Timeout ~500 ms pro Port). Kein Verlass auf VID/PID, damit eine spätere Rust-Firmware mit eigener USB-ID auch gefunden wird.

**Codes sind HID-Usage-IDs (Zahlen), keine Namen.** Tastatur: HID Usage Page 0x07 (z. B. `4` = A, `224` = linkes Strg, `225` = linkes Shift, `227` = linke Win-Taste). Medien: Consumer Page 0x0C (z. B. `233` Lauter, `234` Leiser, `226` Stumm, `205` Play/Pause, `181` Weiter, `182` Zurück, `402` Rechner). Anzeigenamen sind Sache der App.

## Befehle

| Anfrage | Antwort |
|---|---|
| `{"cmd":"hello"}` | `{"ok":true,"device":"macroboard","proto":3,"fw":"circuitpython-0.4","keys":9,"time_ms":12345,"displays":[0,1,2,3,4],"update_mode":false}`; `time_ms` = Effekt-Uhr des Boards (0–191999 ms, läuft im Kreis), damit die App ihre Vorschau im Gleichtakt animiert |
| `{"cmd":"get_config"}` | `{"ok":true,"config":<Config>}` |
| `{"cmd":"set_config","config":<Config>,"save":true}` | `{"ok":true}`; Board prüft und übernimmt sofort. Mit `"save":true` (Standard, wenn das Feld fehlt) auch dauerhaft speichern; mit `"save":false` nur bis zum nächsten Neustart (Live-Vorschau, schont den Flash) |

Fehler: `{"ok":false,"error":"<Text>"}`. Unbekannter Befehl, ungültiges JSON, zu lange Zeile und ungültige Config → Fehlerantwort, Board läuft weiter, alte Belegung bleibt.

## Config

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
- `{"type":"host"}` (v2): Das Board drückt nichts, es meldet die Taste nur per Ereignis. Was passiert, entscheidet die PC-App.
- Unbekannte Felder (in Einträgen, in `leds`, auf oberster Ebene) werden angenommen und **verworfen**: `get_config` liefert nur die Felder aus v1 zurück. Unbekannter `type` oder `effect` → Fehler. (Entscheidung beim Entwurf; das Prüfskript testet es.)

## Verhalten beim Tastendruck

- Taste runter → alle Codes in Listenreihenfolge drücken; Taste hoch → alle loslassen.
- Halten zwei Tasten denselben Code (z. B. beide Strg), wird er erst losgelassen, wenn die letzte dieser Tasten losgelassen ist (Zähler pro Code).
- Lauter (233) und Leiser (234) wiederholt das Board beim Halten selbst: nach 500 ms alle 100 ms erneut antippen. Andere Medientasten wiederholen nicht.
- Einschränkung: Werden zwei verschiedene Medientasten gleichzeitig gehalten, lässt das Loslassen einer beide los (HID-Consumer-Report hat nur einen Platz).

## Ereignisse (v2)

- Bei jedem Wechsel jeder Taste (alle Typen) sendet das Board `{"event":"key","key":<0-8>,"down":true|false}` als eigene Zeile.
- Nur wenn der Datenkanal am PC geöffnet ist (DTR gesetzt). Schreiben blockiert nie lange; geht eine Zeile verloren, wird sie nicht wiederholt.
- Ereignisse können zwischen Anfrage und Antwort eintreffen. Antworten erkennt man an `"ok"`, Ereignisse an `"event"`. Die Reihenfolge der Antworten bleibt strikt.

## OLED-Icons (v3)

- `hello` meldet `displays` (Tasten-Indizes 0–8 mit OLED) und `update_mode` (Taste 1 beim Einstecken: Laufwerk gehört Windows, Icons werden nicht gespeichert).
- `{"cmd":"set_icon","key":<k>,"data":"<Base64, genau 360 Bytes>"}` → `{"ok":true}`; Board zeigt das Icon sofort und speichert `/icons/<k>.bin` (nur bei Änderung). Im Update-Modus: angezeigt, Antwort `{"ok":false,"error":"update_mode"}`.
- `{"cmd":"clear_icon","key":<k>}` → Datei löschen, Tastennummer anzeigen.
- Format: SSD1306-Seitenformat 72×40 – Byte `page*72 + x`, Bit `y % 8` (LSB oben), 1 = Pixel an.
- Taste ohne Display, falsche Länge, kein Base64 → Fehlerantwort.
- Welche Plätze bestückt sind, steht in `settings.toml` (`MACROBOARD_OLEDS = "1,2,3,4,5"`). Die Firmware spricht nur diese an: einen leeren Mux-Kanal auszuwählen legt den Multiplexer bis zum Stromzyklus lahm.

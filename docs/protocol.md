# MacroBoard Protokoll v1

Vertrag zwischen PC-App und Board-Firmware. Jede Firmware muss `tools/check_protocol.py` bestehen.


**Transport:** USB-CDC, der *zweite* serielle Kanal (Datenkanal; bei CircuitPython der zweite COM-Port). UTF-8, eine JSON-Nachricht pro Zeile, Zeilenende `\n`. Max. 2048 Bytes pro Zeile (volle Config mit LEDs ≈ 600 Bytes). Strikt Anfrage → genau eine Antwort, in Reihenfolge.

**Board finden:** Die App öffnet jeden seriellen Port, sendet `hello` und nimmt den, der mit `"device":"macroboard"` antwortet (Timeout ~500 ms pro Port). Kein Verlass auf VID/PID, damit eine spätere Rust-Firmware mit eigener USB-ID auch gefunden wird.

**Codes sind HID-Usage-IDs (Zahlen), keine Namen.** Tastatur: HID Usage Page 0x07 (z. B. `4` = A, `224` = linkes Strg, `225` = linkes Shift, `227` = linke Win-Taste). Medien: Consumer Page 0x0C (z. B. `233` Lauter, `234` Leiser, `226` Stumm, `205` Play/Pause, `181` Weiter, `182` Zurück, `402` Rechner). Anzeigenamen sind Sache der App.

## Befehle

| Anfrage | Antwort |
|---|---|
| `{"cmd":"hello"}` | `{"ok":true,"device":"macroboard","proto":1,"fw":"circuitpython-0.1","keys":9}` |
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
- Unbekannte Felder (in Einträgen, in `leds`, auf oberster Ebene) werden angenommen und **verworfen**: `get_config` liefert nur die Felder aus v1 zurück. Unbekannter `type` oder `effect` → Fehler. (Entscheidung beim Entwurf; das Prüfskript testet es.)

## Verhalten beim Tastendruck

- Taste runter → alle Codes in Listenreihenfolge drücken; Taste hoch → alle loslassen. Halten = gehalten (Wiederholung macht das Betriebssystem). Gilt für `combo` und `consumer`.
- Halten zwei Tasten denselben Code (z. B. beide Strg), wird er erst losgelassen, wenn die letzte dieser Tasten losgelassen ist (Zähler pro Code).
- Das ersetzt die bisherige Logik „Aktion beim Loslassen“ und die eigene Wiederholung bei langem Druck. (Prüfen in der Umsetzung: Wiederholt Windows Lauter/Leiser beim Halten selbst? Falls nicht: Wiederholung für `consumer` in der Firmware nachrüsten, ohne Protokolländerung.)

## Für später reserviert (nicht in v1 umsetzen)

- Ereignisse vom Board an die App, z. B. `{"event":"key","key":3,"down":true}` für Soundboard und Makros. Nachrichten mit `event` statt `ok` sind Ereignisse; die App muss in v1 keine erwarten.


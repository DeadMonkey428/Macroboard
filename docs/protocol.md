# MacroBoard Protokoll v11

Vertrag zwischen PC-App und Board-Firmware. Jede Firmware muss `tools/check_protocol.py` bestehen.


**Transport:** USB-CDC, der *zweite* serielle Kanal (Datenkanal; bei CircuitPython der zweite COM-Port). UTF-8, eine JSON-Nachricht pro Zeile, Zeilenende `\n`. Max. 2048 Bytes pro Zeile (volle Config mit LEDs ≈ 600 Bytes). Strikt Anfrage → genau eine Antwort, in Reihenfolge.

**Board finden:** Die App öffnet jeden seriellen Port, sendet `hello` und nimmt den, der mit `"device":"macroboard"` antwortet (Timeout ~500 ms pro Port). Kein Verlass auf VID/PID, damit eine spätere Rust-Firmware mit eigener USB-ID auch gefunden wird.

**Codes sind HID-Usage-IDs (Zahlen), keine Namen.** Tastatur: HID Usage Page 0x07 (z. B. `4` = A, `224` = linkes Strg, `225` = linkes Shift, `227` = linke Win-Taste). Medien: Consumer Page 0x0C (z. B. `233` Lauter, `234` Leiser, `226` Stumm, `205` Play/Pause, `181` Weiter, `182` Zurück, `402` Rechner). Anzeigenamen sind Sache der App.

## Befehle

| Anfrage | Antwort |
|---|---|
| `{"cmd":"hello"}` | `{"ok":true,"device":"macroboard","proto":11,"fw":"circuitpython-0.16","keys":9,"time_ms":12345,"displays":[0,1,2,3,4],"oled_slots":[0,1,2,3,4],"update_mode":false}`; `time_ms` = Effekt-Uhr des Boards (0–191999 ms, läuft im Kreis), damit die App ihre Vorschau im Gleichtakt animiert |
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
  "press_color": [255,255,255],
  "press_effect": "glow",
  "press_dur": 4
 }
}
```

Regeln:
- `leds.effect`: `"off"` | `"static"` (jede Taste in ihrer Farbe aus `colors`) | `"rainbow"` (wie heute) | `"breathe"` (Farben aus `colors`, Helligkeit pulsiert).
- `leds.brightness`: 0–255 (Gesamthelligkeit). `leds.speed`: 1–10 (für rainbow/breathe; 5 ≈ heutiges Tempo).
- `leds.colors`: genau 9 Einträge `[r,g,b]`, je 0–255.
- Tastendruck-Effekt (v6, Firmware 0.9) – liegt über dem Grundeffekt:
  - `leds.press_effect`: `"glow"` (leuchtet, solange gedrückt) | `"fade"` (Nachglühen) | `"ring"` (Lichtring über das Board) | `"cross"` (Taste + direkte Nachbarn) | `"flash"` (ganzes Board) | `"off"`.
  - `leds.press_color`: `[r,g,b]` oder `null` (= Bunt: Farbrad, wechselt mit Zeit und Taste).
  - `leds.press_dur`: 1–10, Ausklingzeit = Wert × 0,25 s **ab dem Loslassen**; solange gedrückt, voll an.
  - Fehlt `press_effect` (Config von Firmware ≤ 0.8, alte App), deutet die Firmware um: `press_color` null → `off`, sonst `glow`; die alten Grundeffekte `"reactive"` → Grundeffekt `dim` (Tastenfarben bei 8 %) + `fade`, `"ripple"` → `dim` + `ring`. `reactive`/`ripple` werden auch mit `press_effect` so umgedeutet (eine alte App schickt die Felder aus `get_config` mit zurück). Bekannte Grenze: „beim Drücken nichts“ (`press_color` null) aus einer alten App wird dann zu Bunt.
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

## OLED-Plätze (v4)

- `hello` meldet zusätzlich `oled_slots`: die laut `settings.toml` konfigurierten Plätze (Tasten-Indizes 0–8). `displays` = davon tatsächlich gefundene.
- `{"cmd":"set_oled_slots","slots":[0,1,2,3,4]}` → `{"ok":true}`; die Firmware schreibt `MACROBOARD_OLEDS = "1,2,3,4,5"` (Tastennummern 1–9) in `settings.toml` (übrige Zeilen bleiben) und startet nach der Antwort neu (Hard-Reset über `microcontroller.reset()`, ~2 s; der USB-Port verschwindet kurz).
- Fehler: `slots` keine Liste, Eintrag keine Zahl 0–8, doppelte Plätze; im Update-Modus `{"ok":false,"error":"update_mode"}`. Eine leere Liste ist erlaubt (keine Displays).
- Achtung: ein Platz ohne Display legt den Multiplexer bis zum Abstecken lahm.

## Firmware-Update (v4)

- `{"cmd":"write_file","path":"main.py","offset":0,"data":"<Base64, ≤ 1024 Bytes roh>"}` → `{"ok":true,"size":<Bytes in main.py.new>}`. `offset` 0 legt `<path>.new` neu an, sonst muss `offset` = aktuelle Größe der `.new`-Datei sein (sonst Fehler, nichts geschrieben). Unterordner unter `lib/` legt das Board selbst an.
- `{"cmd":"commit_files","files":[{"path":"main.py","size":123,"crc32":456}]}` → prüft *alle* `.new` (Größe, CRC32 wie `binascii.crc32`/zlib, vorzeichenlos). Nur wenn alle stimmen: vorhandene Datei → `<path>.bak` (alte `.bak` wird ersetzt), `.new` → Datei; `{"ok":true}`, danach Hard-Reset (die App wartet bis zu 15 s auf die Antwort). Sonst Fehler, nichts wird ersetzt. Nach dem Neustart: grüne LEDs = Update ok (Markierung `/.update_ok` wird gelöscht), rote = Schreib-/Prüffehler. Doppelte Pfade oder leere Liste → Fehler.
- Erlaubte Pfade: `main.py`, `boot.py`, `protocol.py`, `engine.py`, `leds.py`, `icons_store.py`, `files.py`, `font5x8.bin`, `lib/…` (keine leeren Teile, kein `.`/`..`, kein `\`, kein absoluter Pfad). Nie `settings.toml`, `code.py`, `/icons`.
- Im Update-Modus: beide Befehle → `{"ok":false,"error":"update_mode"}`; die App kopiert dann direkt aufs beschreibbare Laufwerk CIRCUITPY (ebenso bei Boards mit Protokoll < 4).
- Neustart per Hard-Reset, weil ein Soft-Reload `boot.py` überspringt – das Dateisystem bliebe dann für die Firmware schreibgeschützt. Die `files`-Liste muss in eine Zeile (2048 Bytes) passen.
- Laufwerks-Weg: Die App kopiert nur auf ein einziges gefundenes, beschreibbares CIRCUITPY-Laufwerk und erst nach Rückfrage mit Laufwerksbuchstaben; liegt dort keine `protocol.py` mit `"macroboard"`, warnt sie zusätzlich. `settings.toml` und `/icons` werden nie überschrieben.

## Test-Modus (v5)

- `{"cmd":"set_test_mode","on":true|false}` → `{"ok":true,"test_mode":<bool>}`. Im Test-Modus schickt das Board keine Tastendrücke und Medientasten an den PC (auch keine Wiederholungen); Tastenereignisse, LEDs und OLED-Invertieren laufen normal. Beim Einschalten lässt es alle gehaltenen Tasten los.
- Nur im RAM: nach jedem Neustart aus, und das Board schaltet ihn selbst ab, sobald der Datenkanal am PC geschlossen wird (DTR weg) – es bleibt nie unbemerkt „stumm“.
- `hello` meldet `test_mode`. Die App startet im Test-Modus keine Programme und listet stattdessen, was passiert wäre.
- `on` kein Wahrheitswert → Fehler.

## Status-Licht (v7)

`{"cmd":"set_status","colors":[null, [255,0,0], …genau 9]}` → `{"ok":true}`. Farben je Taste vom PC (z. B. Mikro stumm = rot, im Musikmodus die Musikfarben), liegen über dem Grundeffekt; der Druck-Effekt liegt darüber (ab Firmware 0.14, davor deckte der Status ihn zu). Beim eigenen Muster (`custom`) wird der Status nicht angezeigt. `null` = kein Status. Nur im RAM: Neustart oder Trennen der App (DTR weg) löscht sie, die App schickt sie nach jedem Verbinden neu.

## Halten, Doppelt, Ebene 2, Profil, Kurzdruck (v8, Firmware 0.11)

- **Gesten:** Ein Eintrag in `keys`/`layer` darf `hold` und `double` haben. Beides sind schlichte Einträge ohne eigene Gesten; ein `none` darin fällt weg.
  - Ohne Gesten drückt die Taste sofort, wie bisher.
  - Mit `hold`: 400 ms halten → `hold`, solange gehalten. Kürzer → Tippen.
  - Mit `double`: zweiter Druck innerhalb 250 ms nach dem Loslassen → `double`. Sonst nach 250 ms Tippen.
  - Verzögert erkanntes Tippen ist ein kurzer Druck (drücken und gleich loslassen).
- **Ebene 2:** `{"type":"layer"}` (nur in `keys`, als Tippen oder Halten) aktiviert Ebene 2, solange die Taste gehalten wird.
  - `config.layer` hat genau 9 Einträge und ist immer vorhanden (Standard: 9× `none`).
  - Ein `none` auf Ebene 2 fällt auf Ebene 1 durch.
  - Fehlt `layer` in `set_config`, bleibt Ebene 2 unverändert.
- **Speicher:** Zeilen bis 4096 Bytes. Eine Config, die gepackt nicht in 4096 Bytes passt, lehnt `set_config` mit Fehler ab.
- **Ereignis** `{"event":"fire","id":"L3.hold","type":"host"}` bei jeder aufgelösten Geste (auch im Test-Modus).
  - Slot-IDs: `3`, `3.hold`, `3.double`, `L3`, `L3.hold`, `L3.double`.
  - Die App startet bei `type` `host` die Aktion zu dieser ID. Ab v8 löst das `key`-Ereignis keine Aktion mehr aus.
- **Profil:** `{"cmd":"set_profile","keys":[…9],"layer":[…9]}` → `{"ok":true}`. Diese Tasten gelten statt der Config-Tasten.
  - Nur im RAM. `get_config` liefert nie das Profil.
  - `{"cmd":"set_profile","keys":null}` löscht es, ebenso Neustart oder Trennen der App (DTR weg).
- **Kurzdruck** (Makros): `{"cmd":"tap","codes":[224,4]}` oder `{"cmd":"tap","cc":233}` → `{"ok":true}`, das Board drückt und lässt los. Im Test-Modus passiert nichts.
- **Live-OLED:** `{"cmd":"show_icon","key":1,"data":"<Base64, 360 Bytes>"}` → `{"ok":true}`. Das Display zeigt das Bild, gespeichert wird nichts (schnell, schont den Flash).
  - `"data": null` zeigt wieder das gespeicherte Icon.
  - Trennt die App (DTR weg), zeigen alle Live-Displays wieder ihr gespeichertes Icon.

## Einstellungen je Lichteffekt (v9, Firmware 0.12)

`leds.fx` ist ein Objekt `{Effekt: {Einstellung: Ganzzahl}}`. Fehlende Werte gelten als Standard, Unbekanntes fällt weg.
Ein Wert außerhalb des Bereichs lehnt die Config ab.

| Effekt | Einstellung | Bereich | Standard | Wirkung |
|---|---|---|---|---|
| `rainbow` | `width` | 1–10 | 5 | Farbspreizung über das Board |
| `wave` | `width` | 1–10 | 5 | Wellenlänge |
| `wave` | `dir` | 0–3 | 0 | diagonal, waagrecht, senkrecht, von der Mitte |
| `plasma` | `width` | 1–10 | 5 | Größe der Muster |
| `comet` | `tail` | 1–7 | 3 | Schweiflänge in Tasten |
| `twinkle` | `density` | 1–10 | 3 | Anteil leuchtender Tasten in Zehnteln |
| `breathe` | `low` | 0–9 | 0 | Untergrenze in Zehnteln |
| `dim` | `level` | 1–10 | 4 | Stärke in 2-%-Schritten |

Die Standards ergeben das Bild von Firmware 0.11. Ausnahme ist `twinkle`: Dort sind andere Tasten an, im Mittel aber
ähnlich viele. Schickt eine App `leds` ohne `fx`, bleiben die gespeicherten Einstellungen erhalten.

## Ruhezustand (v10, Firmware 0.13)

`{"cmd":"set_sleep","on":true|false}` → `{"ok":true}`. Gilt nur im RAM: LEDs aus, OLEDs abgeschaltet (Inhalt bleibt).
Die App schickt es, wenn der PC gesperrt ist oder eine einstellbare Zeit lang keine Eingabe kam. Schließt die App den
Datenkanal (DTR), wacht das Board sofort auf.

## Eigenes Muster (v11, Firmware 0.16)

`leds.effect: "custom"` spielt eine Folge von Schritten ab; jeder Schritt legt die Farbe jeder Taste fest.

| Feld | Werte | Standard |
|---|---|---|
| `pattern` | 1–24 Schritte `{"seconds": 0–60 (Raster 0,05), "colors": "rrggbb"×9}` – 54 Hex-Zeichen, Taste 1–9 | rot |
| `pattern_name` | Text, höchstens 24 Zeichen (erscheint in der App auf der Effekt-Kachel) | `""` |
| `pattern_speed` | 0,25–3 (Raster 0,05), teilt alle Dauern | 1 |
| `pattern_mode` | `"loop"` (von vorn) \| `"pingpong"` (vor und zurück) | `"loop"` |
| `pattern_transition` | `"cut"` (harter Wechsel) \| `"fade"` (letzte ≤ 0,25 s jedes Schritts überblenden) | `"cut"` |
| `pattern_gradient` | `true`: jede Taste als Verlauf zwischen Taste 1 und Taste 9 des Schritts | `false` |

Schritte mit 0 s werden übersprungen. Fehlende Felder bleiben aus der gespeicherten Config weg (jedes Byte zählt:
Config samt Muster muss in 4 KB passen und in eine `set_config`-Zeile). Statt `colors` als Text nimmt die Firmware
auch eine Liste aus 9 `[r,g,b]` oder eine einzelne Farbe `color` an – so speicherte Firmware 0.15 – und wandelt sie
beim Laden in Text um. Ältere Firmware kennt `custom` nicht und lehnt die Config ab; die App bietet das Muster
deshalb erst ab v11 an.

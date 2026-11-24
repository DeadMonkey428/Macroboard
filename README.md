# MacroBoard

Makro-Tastatur mit 9 Tasten, 9 RGB-LEDs und optionalen OLEDs auf Basis eines Raspberry Pi Pico (RP2040).

| Ordner | Inhalt |
|---|---|
| `firmware/` | CircuitPython-Firmware (Board) |
| `desktop/` | Desktop-App zum Einstellen (Tauri), siehe `desktop/README.md` |
| `tools/` | `check_protocol.py` (prüft eine Firmware gegen das Protokoll), Testvektor-Generator |
| `docs/protocol.md` | Protokoll zwischen App und Board (v10) |
| `pcb/` | Platinen-Renderings |

## Firmware aufspielen

1. Pico mit gedrückter BOOTSEL-Taste einstecken → Laufwerk `RPI-RP2`.
2. CircuitPython 9.2.4 (Raspberry Pi Pico, de_DE) als `.uf2` darauf ziehen → Laufwerk `CIRCUITPY`.
3. Aus `firmware/` kopieren: `boot.py`, `main.py`, `protocol.py`, `engine.py`, `leds.py`, `icons_store.py`, `files.py`, `font5x8.bin`, `settings.toml`, `lib/`. Keine `code.py` auf dem Board lassen (hat Vorrang vor `main.py`).
4. Board einmal ab- und anstecken (aktiviert den Datenkanal aus `boot.py`).
5. Prüfen: `python tools/check_protocol.py` → `0 Fehler`.

Danach geht jedes Update aus der App: **⚙ Einstellungen → „⬆ Firmware aktualisieren“**. Das Board startet danach selbst neu; **grüne** LEDs = Update ok, **rote** = Fehler (alte Firmware läuft weiter).

### Update-Modus (Notfall)

Läuft die Firmware nicht mehr: Board abstecken, **Taste 1 halten** und einstecken – die LEDs pulsieren gelb, das Laufwerk `CIRCUITPY` ist dann für Windows beschreibbar. In der App „Firmware aktualisieren“ wählen: sie nennt das Laufwerk und kopiert nach Rückfrage direkt darauf. Danach ohne Taste 1 ab- und anstecken.

### OLED-Plätze

Welche Tasten ein Display haben, steht in `settings.toml` (`MACROBOARD_OLEDS = "1,2,3,4,5"`, Tastennummern 1–9) und lässt sich in der App unter ⚙ Einstellungen setzen. **Nur bestückte Plätze eintragen:** einen leeren Kanal am Multiplexer (TCA9548A) anzusprechen legt alle Displays daran bis zum Abstecken lahm. Die Firmware läuft dann ohne diese Displays weiter.

Taste 9 (U10) hängt direkt am I²C-Bus, nicht am Multiplexer. Mit derselben Adresse `0x3C` wie die Mux-Displays empfängt U10 auch alles, was an ein Mux-Display geht (der gewählte Kanal ist mit dem Hauptbus verbunden) – es zeigt dann deren Bilder mit. Abhilfe in Hardware: U10 per Adress-Lötbrücke auf `0x3D` stellen; in `main.py` beim Anlegen des Displays für Taste 9 (`key == 8`) dann `addr=0x3D` verwenden.

## Tests

```
python -m pytest firmware tools -q
cd desktop && npm test && cd src-tauri && cargo test
```

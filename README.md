# MacroBoard

Makro-Tastatur mit 9 Tasten, 9 RGB-LEDs und optionalen OLEDs auf Basis eines Raspberry Pi Pico (RP2040).

| Ordner | Inhalt |
|---|---|
| `firmware/` | CircuitPython-Firmware (Board) |
| `desktop/` | Desktop-App zum Einstellen (Tauri), siehe `desktop/README.md` |
| `tools/` | `check_protocol.py` (prüft eine Firmware gegen das Protokoll), Testvektor-Generator |
| `docs/protocol.md` | Protokoll zwischen App und Board (v2) |
| `pcb/` | Platinen-Renderings |

## Firmware aufspielen

1. Pico mit gedrückter BOOTSEL-Taste einstecken → Laufwerk `RPI-RP2`.
2. CircuitPython 9.2.4 (Raspberry Pi Pico, de_DE) als `.uf2` darauf ziehen → Laufwerk `CIRCUITPY`.
3. Aus `firmware/` kopieren: `boot.py`, `main.py`, `protocol.py`, `engine.py`, `leds.py`, `icons.py`, `font5x8.bin`, `lib/`. Keine `code.py` auf dem Board lassen (hat Vorrang vor `main.py`).
4. Board einmal ab- und anstecken (aktiviert den Datenkanal aus `boot.py`).
5. Prüfen: `python tools/check_protocol.py` → `0 Fehler`.

## Tests

```
python -m pytest firmware tools -q
cd desktop && npm test && cd src-tauri && cargo test
```

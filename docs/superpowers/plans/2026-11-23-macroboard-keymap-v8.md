# Profile, Ebene 2, Halten/Doppelt, Makros – Implementation Plan

**Goal:** Tastenmodell v8 (Gesten, Ebene 2), Profile je Programm, Makros.
**Spec:** docs/superpowers/specs/2026-11-23-macroboard-keymap-v8-design.md
**Global Constraints:** Firmware `circuitpython-0.11`, Protokoll 8. Ein Eintrag ohne Gesten bleibt Byte für Byte gleich
(OLED-„Gesichter“). Profile nur im RAM des Boards.

## Review Focus
- Ein Profil darf nie in den Flash geraten: nicht über `get_config`, Autosave, `flush()` oder Neuverbinden.
- Hängende Tasten oder Ebenen beim Profilwechsel, wenn die App getrennt wird, oder wenn eine Geste offen ist,
  während die Belegung wechselt.
- Firmware ≤ 0.10: kein `set_profile`/`tap` und keine Gesten-Felder senden. Die Oberfläche sperrt die Bedienelemente.
- Zwei schnelle Änderungen am selben Profil (`setSlot` und dann `setSlotAction`) dürfen sich nicht überschreiben.
- Makro: Reihenfolge Tasten → Text (Board-Tap vor der Antwort), doppelter Druck startet es nicht doppelt.

### Task 1: Firmware (engine.py, protocol.py, main.py, Tests, protocol.md) – erledigt e35382a
### Task 2: Rust (board.rs Fire, keymap.rs, macros.rs, app.rs, lib.rs) – erledigt 9c354f0
### Task 3: Oberfläche (keymap.ts, store.ts, ProfileBar, KeyEditor, MacroEditor, BoardView, Soundboard)

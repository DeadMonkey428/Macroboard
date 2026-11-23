# Test-Modus Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Test-Modus: Board tippt nichts, App startet nichts, App listet simulierte Aktionen.
**Architecture:** RAM-Flag in der Firmware (protocol.Mode), von main.py beim HID-Senden geprüft; Rust spiegelt das Flag aus hello/set_test_mode in State und überspringt Programmstarts; UI baut die Liste aus den `key`-Ereignissen.
**Tech Stack:** CircuitPython 9.2.4, Tauri 2/Rust, Svelte 5.
**Spec:** docs/superpowers/specs/2026-11-23-macroboard-test-mode-design.md

## Global Constraints
- Protokoll `proto` 5, Firmware `circuitpython-0.8`.
- Test-Modus nie dauerhaft gespeichert.

## Review Focus
- App beendet / Board abgesteckt während Test-Modus → Board tippt danach wieder normal.
- Taste gehalten beim Einschalten → nichts bleibt am PC „gedrückt“.
- Alte Firmware (v4) → Schalter gesperrt, kein Fehler-Spam.
- Wiederverbinden → App-Anzeige folgt dem `hello` (aus).
- Lauter/Leiser gehalten im Test-Modus → keine Wiederholungen an den PC.

### Task 1: Firmware-Protokoll
**Files:** firmware/protocol.py, firmware/test_protocol.py
**Interfaces:** Produces `protocol.Mode` (Attribut `test: bool`), `handle_line(..., mode=None)`.
- [ ] Tests: set_test_mode on/off → Antwort + mode.test; `on` kein bool → Fehler; ohne mode-Objekt → Fehler; hello meldet `test_mode`; HELLO proto 5 / fw 0.8.
- [ ] RED sehen, implementieren, GREEN, commit.

### Task 2: Firmware main.py
**Files:** firmware/main.py
- [ ] `mode = protocol.Mode()` an handle_line; HID (press/release/repeats) nur wenn `not mode.test`; beim Einschalten `release_all()`; abschalten, wenn `data_port.connected` False. (Hardware – Hand-Test.)

### Task 3: Rust
**Files:** desktop/src-tauri/src/board.rs, app.rs, lib.rs
**Interfaces:** Produces `State.test_mode: bool`, Command `set_test_mode(on: bool) -> Result<(), String>`.
- [ ] Test: parse_hello liest `test_mode` (fehlt → false). RED/GREEN.
- [ ] on_event: Programmstart überspringen, wenn test_mode.

### Task 4: UI + Doku + Bundle
**Files:** desktop/src/lib/store.ts, neue components/TestLog.svelte, +page.svelte, docs/protocol.md, target/debug/firmware
- [ ] Schalter, Hinweis, Liste (20 Einträge) aus `key`-Ereignissen; Text via comboLabel/keyFace.
- [ ] protocol.md v5-Abschnitt; svelte-check, vitest, cargo, pytest grün; commit.

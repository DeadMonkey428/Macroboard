# Stumm-Taste mit Status-Licht Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Aktion „Mikro stumm“ + rotes Status-Licht für Mikro-/Stumm-Tasten.
**Architecture:** Firmware nimmt RAM-Status-Farben an (`set_status`), Rust-Audio-Thread liest Windows-Mute, Timer schickt Farben bei Änderung.
**Tech Stack:** CircuitPython 9, Rust (`windows` 0.62 Core Audio), Svelte 5.
**Spec:** docs/superpowers/specs/2026-11-23-macroboard-status-feedback-design.md

## Global Constraints
- Firmware `circuitpython-0.10`, Protokoll 7. Status rot = `[255,0,0]`.
- Arbeit nur im Worktree `D:\vscode\MacroBoard-status` (die Dev-App kopiert sonst halbfertige Firmware).

## Review Focus
- App schließt / Board getrennt → Board zeigt keinen roten Rest (DTR-Reset).
- Board neu verbunden oder hart neu gestartet → Status kommt wieder (Cache-Reset).
- Kein Mikro / Gerät entfernt → kein Fehler-Spam, Status einfach aus.
- Firmware < 0.10 → kein `set_status` (sonst Fehler-Toast „unbekannter Befehl“).
- Taste von Mikro auf etwas anderes umgestellt → Rot verschwindet sofort.

---

### Task 1: Firmware `set_status`
**Files:** firmware/protocol.py, main.py, test_protocol.py, tools/check_protocol.py, docs/protocol.md
- [ ] Tests: `set_status` setzt `mode.status`, lehnt ≠9 Einträge / kaputte Farben / fehlenden mode ab; hello v7/0.10.
- [ ] `Mode.status = [None]*9`; Befehl; main.py: Reset bei DTR weg, Farben nach `frame()` drüber.

### Task 2: Status-Farben berechnen (Rust, rein)
**Files:** Create desktop/src-tauri/src/status.rs
**Produces:** `status_colors(config: &Value, actions: &Actions, audio: Audio) -> Vec<Option<[u8;3]>>` (9), `Audio { mic: Option<bool>, speaker: Option<bool> }`.
- [ ] Tests: Mikro-Taste rot nur bei mic=Some(true); Code 226 rot bei speaker=Some(true); host-Taste ohne mic-Aktion nie; None = aus.

### Task 3: Audio-Thread + Anbindung
**Files:** Create desktop/src-tauri/src/audio.rs; Modify app.rs, lib.rs, Cargo.toml
- [ ] `AudioMonitor::start() -> AudioMonitor`, `toggle_mic()`, `state() -> Audio`; Windows Core Audio, eigener COM-Thread.
- [ ] State: `audio`, `status_leds`; Timer: Farben berechnen, bei Änderung + proto ≥ 7 `set_status`; Cache-Reset in `set_connection`.
- [ ] on_event: `kind == "mic"` vor plan_launch.

### Task 4: Oberfläche
**Files:** store.ts, apps.ts, labels.ts, testLog.ts (+Tests), KeyEditor.svelte, BoardView.svelte
- [ ] `isMicKey`; isAppEntry schließt mic aus; Gesicht 🎤 „Mikro“; Test-Log „Mikro stumm schalten“.
- [ ] Medien-Reiter: Chip „🎤 Mikro stumm“; Vorschau legt `status_leds` drüber.

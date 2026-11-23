# Soundboard Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Tasten spielen Sounds aus einer App-Bibliothek ab.
**Architecture:** `sounds.rs` = Bibliothek (reine Logik, getestet) + Audio-Thread (rodio). `Shared` hält Bibliothek + Player, State zeigt die Bibliothek; on_event spielt Aktionen `kind: "sound"`. UI: Reiter „Sounds“ + SoundLibrary-Komponente.
**Tech Stack:** Rust/rodio 0.23, Svelte 5.
**Spec:** docs/superpowers/specs/2026-11-23-macroboard-soundboard-design.md

## Global Constraints
- Formate: mp3, wav, ogg, flac. Lautstärken 0.0–1.0.
- Keine Firmware-Änderung.

## Review Focus
- Kein Audiogerät / Gerät abgezogen → Fehlermeldung, App läuft weiter.
- Kaputte/fremde Datei → Fehlermeldung beim Hinzufügen oder Abspielen, kein Absturz.
- Gleicher Dateiname zweimal hinzugefügt → zwei getrennte Sounds.
- Sound gelöscht, Taste noch belegt → Taste geleert.
- Test-Modus → nichts abgespielt.

### Task 1: Bibliothek (sounds.rs)
**Interfaces:** Produces `Library { sounds: Vec<Sound>, master: f32 }`, `Sound { id, name, file, volume }`, `Library::load(&Path)`, `save(&Path)`, `add(&mut self, dir, src) -> Result<Sound,String>`, `remove(&mut self, dir, id) -> bool`, `get(id)`.
- [ ] Tests: add kopiert + eindeutige IDs + falsche Endung abgelehnt; remove löscht Datei; kaputte JSON → leer.
### Task 2: Audio-Thread + Anbindung (app.rs, lib.rs)
- [ ] `SoundPlayer::toggle(id, path, vol) -> Result<(),String>`, `stop_all()`; on_event (nicht im Test-Modus); Commands add_sounds, remove_sound, update_sound, set_sound_master, play_sound, stop_sounds; State.sounds/sound_master.
### Task 3: UI
- [ ] Reiter Sounds, SoundLibrary.svelte, keyFace/describeAction für Sounds (Tests), Drag & Drop von Audiodateien auf eine Taste.

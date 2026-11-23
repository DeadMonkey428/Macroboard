# Soundboard-Seite Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Sounds auf einer eigenen Soundboard-Seite als Kacheln (Suche, Sortierung, Probehören, Verwalten); die Seitenleiste wird zum schlanken Wähler.

**Architecture:** Neuer Befehl `playing_sounds` fragt den Audio-Thread nach laufenden Ids. Reine Filter-/Sortierlogik in `soundboard.ts` (getestet), UI in `Soundboard.svelte`, `SoundLibrary.svelte` wird zum Wähler.

**Tech Stack:** Rust/Tauri 2, rodio 0.23, Svelte 5, vitest.

**Spec:** docs/superpowers/specs/2026-11-23-macroboard-soundboard-page-design.md

## Global Constraints
- Farben/Abstände nur über theme.css-Variablen.
- Texte deutsch.
- Branch: feature/soundboard (Fortsetzung).

## Review Focus
- Suche mit Umlauten/Großschreibung („Tür“ findet „TÜR-Knall“).
- Sound gelöscht, während er läuft → Kachel verschwindet, kein Fehler-Toast vom Polling.
- Seite verlassen → Polling stoppt.
- Drop auf die Soundboard-Seite mit Nicht-Audio-Dateien → werden ignoriert, Audio wird hinzugefügt.
- Leere Bibliothek / Suche ohne Treffer → Hinweis statt leerem Raster.

---

### Task 1: `playing_sounds` im Backend
**Files:** Modify `desktop/src-tauri/src/sounds.rs`, `app.rs`, `lib.rs`
**Produces:** Tauri-Befehl `playing_sounds() -> Vec<String>`.
- [ ] Test `playing_is_empty_without_sounds` (SoundPlayer::start().playing() == []), dazu im ignorierten Gerätetest: nach toggle an enthält `playing()` die Id, nach toggle aus nicht.
- [ ] RED, dann `Cmd::Playing { reply }` + `SoundPlayer::playing(&self) -> Vec<String>` (nach `retain`), `Shared::playing_sounds`, Befehl registrieren. GREEN, `cargo test`.
- [ ] Commit.

### Task 2: Filter/Sortierung
**Files:** Create `desktop/src/lib/soundboard.ts`, `desktop/src/lib/soundboard.test.ts`
**Produces:** `filterSounds(sounds: Sound[], query: string, sort: "name" | "new"): Sound[]`, `keysFor(actions: Record<string, Action>, id: string): number[]` (0-basiert, aufsteigend).
- [ ] Tests: Suche case-insensitiv inkl. Umlaute (`toLocaleLowerCase("de")`), Leerzeichen getrimmt; "name" sortiert mit `localeCompare("de")`; "new" absteigend nach Id; `keysFor` findet nur `kind === "sound"`.
- [ ] RED → implementieren → GREEN (`npx vitest run`). Commit.

### Task 3: UI
**Files:** Create `desktop/src/lib/components/Soundboard.svelte`; Modify `SoundLibrary.svelte`, `routes/+page.svelte`
- [ ] Seite laut Spec; Polling `playing_sounds` alle 300 ms per `$effect` mit Cleanup, Fehler still ignoriert.
- [ ] `+page.svelte`: `page` um `"sounds"`, Header-Button; Drop auf der Sounds-Seite → alle Audio-Pfade an `add_sounds`.
- [ ] SoundLibrary → Wähler (Suche, Liste ○/● Name ▶, „🎵 Soundboard öffnen“ via `onopen`-Prop).
- [ ] `npm run check`, `npx vitest run`, Commit.

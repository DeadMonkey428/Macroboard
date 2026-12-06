# MacroBoard Desktop-App

Tauri 2 (Rust) + SvelteKit. Stellt Tasten und Beleuchtung des MacroBoards ein, startet Programme per Taste und läuft im Tray.

## Voraussetzungen (Windows)

- Rust (stable-msvc) – `winget install Rustlang.Rustup`
- Node.js ≥ 20
- WebView2 (in Windows 11 enthalten), Visual Studio Build Tools (C++)

## Entwickeln

```
cd desktop
npm install
npm run tauri dev
```

Tests: `npm test` (TypeScript) und `cargo test` in `src-tauri/`.
Hinweis Git Bash: Tests aus `D:/…` starten, nicht `d:/…` – sonst lädt Vitest sich doppelt.

## Bauen

```
npm run tauri build
```

Installer: `src-tauri/target/release/bundle/nsis/MacroBoard_*_x64-setup.exe` (und `msi/`).

## Aufbau

- `src-tauri/src/board.rs` – serielle Verbindung, Protokoll (`docs/protocol.md`), Port-Suche
- `src-tauri/src/app.rs` – Zustand, Verbindungs-Thread, Autosave, Tastenereignisse → Aktionen
- `src-tauri/src/autosave.rs` – Vorschau gedrosselt, dauerhaft speichern 2 s nach letzter Änderung
- `src-tauri/src/actions.rs` – `actions.json` (in `%APPDATA%\app.macroboard.desktop\`), Programme starten
- `src-tauri/src/audio.rs` – Mikro/Lautsprecher stumm, Musik-Analyse (Windows-Loopback, nur wenn „Auf Musik reagieren“ an ist)
- `src-tauri/src/keymap.rs` – Profile je Programm
- `src/lib/leds.ts` – LED-Effekte samt eigenem Muster, identisch zu `firmware/leds.py` (Testvektoren: `python tools/gen_led_vectors.py`)
- `src/lib/components/LedPatternEditor.svelte` – Seite „Muster“
- `src/theme.css` – alle Farben/Abstände der Optik

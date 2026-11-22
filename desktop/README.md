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

- `src-tauri/src/board.rs` – serielle Verbindung, Protokoll v2 (`docs/protocol.md`), Port-Suche
- `src-tauri/src/app.rs` – Zustand, Verbindungs-Thread, Autosave, Tastenereignisse → Aktionen
- `src-tauri/src/autosave.rs` – Vorschau gedrosselt, dauerhaft speichern 2 s nach letzter Änderung
- `src-tauri/src/actions.rs` – `actions.json` (in `%APPDATA%\app.macroboard.desktop\`), Programme starten
- `src/lib/leds.ts` – LED-Effekte, identisch zu `firmware/leds.py` (Testvektoren: `python tools/gen_led_vectors.py`)
- `src/theme.css` – alle Farben/Abstände der Optik

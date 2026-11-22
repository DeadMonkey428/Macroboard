# MacroBoard Desktop-App (Schritt 2) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Tauri-Desktop-App im Stil „Neon dunkel“ mit Live-Board-Abbild, sofortigen Änderungen mit Autosave, Programmstart per Taste, Tray/Autostart; Firmware und Protokoll auf v2.

**Architecture:** Firmware v2 ergänzt Tastentyp `host`, Tastenereignisse und die Effekt-Uhr in `hello`. Das Rust-Backend besitzt allen Zustand: ein Worker-Thread besitzt den seriellen Port (Anfragen per Kanal, Ereignisse per Callback), ein Autosave-Modul entscheidet über Vorschau/Speichern, ein Aktions-Modul öffnet Programme. Die Svelte-Oberfläche ist reine Ansicht und wird beim Schließen in den Tray zerstört.

**Tech Stack:** CircuitPython 9.2.4; Rust 1.100 + Tauri 2 (Plugins single-instance, autostart, dialog, opener), `serialport` 4, `serde_json`; Svelte 5 + TypeScript + Vite, Vitest; Python 3.14 + pytest für Firmware-Logik und Prüfskript.

**Spec:** `docs/superpowers/specs/2026-11-22-macroboard-desktop-app-design.md` (baut auf `docs/superpowers/specs/2026-11-22-macroboard-konfiguration-design.md` und `docs/protocol.md` auf)

## Global Constraints

- Branch `feature/desktop-app`, abgezweigt von `feature/konfiguration` (Stand `8b3abaa`).
- Firmware-Module bleiben CircuitPython- **und** CPython-tauglich (keine typing/dataclasses/copy, json ohne Keyword-Argumente).
- Protokoll v2: `hello` → `{"ok":true,"device":"macroboard","proto":2,"fw":"circuitpython-0.2","keys":9,"time_ms":<0..191999>}`; Tastentyp `{"type":"host"}`; Ereignis `{"event":"key","key":<0-8>,"down":<bool>}` nur wenn Datenkanal am PC offen, Schreiben blockiert nie. Rest wie v1 (2048 Bytes/Zeile, `save`-Flag, Fehlerform).
- App setzt `proto >= 2` voraus, sonst Status „Firmware zu alt“.
- Vorschau gedrosselt ≤ 10/s (≥ 100 ms Abstand), dauerhaft speichern 2000 ms nach letzter Änderung, beim Beenden sofort.
- Ports: jeder mit Lese- und Schreib-Timeout; Vollsuche (alle USB-Ports, VID 0x239A zuerst) bei Start, „Neu suchen“ und neuem Port; Hintergrund-Suche alle 2 s nur VID 0x239A. DTR beim Öffnen setzen.
- PC-Aktionen in `%APPDATA%\MacroBoard\actions.json` (Tauri `app_config_dir` bzw. `dirs`-Äquivalent), Form `{"keys":{"<0-8>":{"kind":"open","target":"…","args":"…","label":"…"}}}`; Ausführen bei `down`, einmal pro Druck.
- Optik nur über CSS-Variablen in `desktop/src/theme.css` (Neon dunkel: Hintergrund `#0d0f14`, Fläche `#171a22`, Rand `#262b36`, Text `#e6e9ef`, Akzent `#7c5cff`→`#ff2e88`).
- Fenster schließen = Fenster zerstören, App bleibt im Tray; Tray-Menü „Öffnen“, „Beenden“; Autostart startet ohne Fenster (`--hidden`); zweite Instanz öffnet/fokussiert das Fenster.
- UI-Texte Deutsch.

## Review Focus

- App startet ohne Board, Board wird später angesteckt → verbindet sich ohne Klick innerhalb ~2 s. Test in Task 4.
- Board mit alter Firmware (Prototyp, `proto:1`) → Status „Firmware zu alt“, kein Absturz, keine Schreibversuche. Test in Task 4.
- `actions.json` fehlt, ist kaputt, oder Ziel wurde gelöscht → App läuft, leere Aktionen bzw. Fehlermeldung, kaputte Datei wird als `.bak` gesichert. Test in Task 5.
- Regler schnell ziehen und innerhalb von 2 s beenden → höchstens 10 Vorschauen/s, genau ein dauerhaftes Speichern (beim Beenden). Test in Task 3.
- `host`-Taste gedrückt, während die App nicht läuft → Board läuft flüssig weiter, andere Tasten funktionieren. Hardware-Pfad (`data_port.connected`) nicht unit-testbar: Hand-Test in Task 1 Step 9 (Prüfskript beendet, Tasten drücken) und Task 9.

---

### Task 1: Firmware und Protokoll v2

**Files:**
- Modify: `firmware/protocol.py`, `firmware/test_protocol.py`, `firmware/main.py`, `docs/protocol.md`
- Move: `app/macroboard_app/client.py` → `tools/macroboard_client.py`; `app/test_client.py` → `tools/test_client.py` (Import anpassen)
- Modify: `tools/check_protocol.py`

**Interfaces:**
- Produces (`protocol.py`): `HELLO["proto"] == 2`, `HELLO["fw"] == "circuitpython-0.2"`; `handle_line(line, config, time_ms=0)` – `hello`-Antwort enthält `time_ms`; `validate_keys` akzeptiert `{"type":"host"}` (normalisiert ohne Zusatzfelder); `key_event(i: int, down: bool) -> bytes` (JSON-Zeile mit `\n`); `EFFECT_WRAP_MS = 192000`.
- `engine.KeyEngine` braucht keine Änderung (`host` liefert `([], None)`); Test belegt das.

- [ ] **Step 1: Branch** `git checkout -b feature/desktop-app`.
- [ ] **Step 2: Write failing tests** in `firmware/test_protocol.py`: `test_hello_v2` (`proto==2`, `time_ms` aus Argument übernommen, z. B. 12345); `test_host_type` (`{"type":"host","x":1}` → `{"type":"host"}`); `test_key_event` (`json.loads(key_event(3, True)) == {"event":"key","key":3,"down":True}`, endet mit `\n`). In `firmware/test_engine.py`: `test_host_presses_nothing` (down/up → `([], None)`).
- [ ] **Step 3: Run** `python -m pytest firmware -q` → neue Tests FAIL.
- [ ] **Step 4: Implement** in `protocol.py`.
- [ ] **Step 5: Run** `python -m pytest firmware -q` → PASS.
- [ ] **Step 6: main.py:** Effekt-Uhr `eff_ms = (eff_ms + Δ) % EFFECT_WRAP_MS` (Δ aus `ticks_diff`, ersetzt `now % EFFECT_WRAP_MS`), `handle_line(line, config, eff_ms)`, bei jedem Tastenwechsel `if data_port and data_port.connected: data_port.write(protocol.key_event(i, state))` (vorhandenes `write_timeout` 0.1 s bleibt; Fehler fängt der `tick()`-Schutz), Startmeldung „Protokoll v2“.
- [ ] **Step 7: Prüfskript:** Client nach `tools/macroboard_client.py` verschieben (`git mv`), `check_protocol.py` importiert von dort; Prüfungen ergänzen: `proto == 2`, `0 <= time_ms < 192000`, `host` wird angenommen und zurückgelesen; neuer Modus `--events [Sekunden]` (Standard 15) liest Ereigniszeilen und gibt sie aus (Hand-Test). Antworten von Ereignissen trennen: `send_raw` überspringt Zeilen mit `"event"` und liest weiter.
- [ ] **Step 8: Test für Step 7** in `tools/test_client.py`: `test_events_are_skipped_in_replies` (FakeSerial liefert erst `{"event":"key",…}` dann `{"ok":true}` → `request` gibt die ok-Antwort). Run `python -m pytest firmware tools -q` → PASS.
- [ ] **Step 9: Deploy + verify:** `firmware/{main,protocol}.py` aufs CIRCUITPY-Laufwerk, `python tools/check_protocol.py` → 0 Fehler; `python tools/check_protocol.py --events` und eine Taste drücken → Ereignis-Zeilen für down/up.
- [ ] **Step 10: docs/protocol.md** auf v2 (Abschnitte aus der Spec übernehmen, Hinweis: zwei gehaltene Medientasten – Loslassen einer lässt beide los).
- [ ] **Step 11: Commit** `git add -A firmware tools docs/protocol.md app && git commit -m "Protokoll v2: host-Tasten, Ereignisse, Effekt-Uhr"`

### Task 2: Tauri-Projekt anlegen

**Files:**
- Create: `desktop/` (Vorlage `svelte-ts`), `desktop/src/theme.css`, `desktop/vitest.config.ts`
- Modify: `desktop/src-tauri/Cargo.toml`, `desktop/src-tauri/tauri.conf.json`, `.gitignore` (`desktop/node_modules/`, `desktop/src-tauri/target/`, `desktop/dist/`)

- [ ] **Step 1: Scaffold:** `npm create tauri-app@latest desktop -- --template svelte-ts --manager npm --identifier app.macroboard.desktop --yes` (falls die CLI Flags anders nennt: interaktiv gleiche Werte). `cd desktop && npm install`.
- [ ] **Step 2: Abhängigkeiten:** Rust: `serialport = "4"`, `serde_json`, `serde` (derive), `tauri` mit Feature `tray-icon`, `tauri-plugin-single-instance`, `tauri-plugin-autostart`, `tauri-plugin-dialog`, `tauri-plugin-opener` (`cargo add` im `src-tauri`). JS: `@tauri-apps/plugin-dialog`, `@tauri-apps/plugin-autostart`, `vitest` (dev).
- [ ] **Step 3: Konfiguration:** `tauri.conf.json`: Produktname „MacroBoard“, **keine** Fenster in `app.windows` (Fenster entsteht im Code); Capabilities für dialog/autostart/opener/event. `package.json` Script `"test": "vitest run"`.
- [ ] **Step 4: Rauchtest:** `cd desktop/src-tauri && cargo test` → 0 Tests, Build ok; `cd desktop && npm test` → „no test files“ bzw. ok; `npm run build` → ok.
- [ ] **Step 5: Commit** `git add desktop .gitignore && git commit -m "desktop: Tauri-Projekt angelegt"`

### Task 3: Autosave-Logik (Rust)

**Files:**
- Create: `desktop/src-tauri/src/autosave.rs` (+ `mod autosave;` in `lib.rs`)

**Interfaces:**
- Produces:
  ```rust
  pub enum Out { Preview, Save }
  pub struct Autosave { /* privat */ }
  impl Autosave {
      pub fn new() -> Self;
      pub fn changed(&mut self, now_ms: u64);          // Config geändert
      pub fn poll(&mut self, now_ms: u64) -> Vec<Out>; // was jetzt zu tun ist
      pub fn flush(&mut self) -> Option<Out>;           // beim Beenden: Some(Save) wenn ungespeichert
      pub fn is_dirty(&self) -> bool;
  }
  pub const PREVIEW_MIN_MS: u64 = 100; pub const SAVE_AFTER_MS: u64 = 2000;
  ```
  Vorschau: erste Änderung → `Preview` beim nächsten `poll`, danach frühestens 100 ms nach der letzten Vorschau, nur wenn seitdem geändert. Save: 2000 ms nach der **letzten** Änderung, einmal.

- [ ] **Step 1: Write failing tests** (`#[cfg(test)]` im Modul): `single_change_previews_then_saves` (changed(0) → poll(0)=[Preview], poll(1999)=[], poll(2000)=[Save], poll(5000)=[]); `drag_is_throttled` (changed alle 10 ms von 0 bis 1000, poll nach jedem → Anzahl Preview ≤ 11 und ≥ 9, kein Save vor 3000, poll(3000) enthält genau ein Save); `flush_saves_only_when_dirty` (neu → flush()=None; changed(0) → flush()=Some(Save), danach is_dirty()=false, poll(5000)=[]); `last_change_previewed` (changed(0), poll(0), changed(50), poll(60)=[], poll(100)=[Preview]).
- [ ] **Step 2: Run** `cargo test autosave` → FAIL (kompiliert nicht).
- [ ] **Step 3: Implement** `autosave.rs`.
- [ ] **Step 4: Run** `cargo test autosave` → PASS.
- [ ] **Step 5: Commit** `git commit -am "desktop: Autosave-Logik"` (neue Datei vorher `git add`).

### Task 4: Board-Verbindung (Rust)

**Files:**
- Create: `desktop/src-tauri/src/board.rs`

**Interfaces:**
- Produces:
  ```rust
  pub trait Link: Send {                       // abstrahiert den Port, Fake im Test
      fn write_all(&mut self, data: &[u8]) -> std::io::Result<()>;
      fn read_line(&mut self) -> std::io::Result<Option<Vec<u8>>>; // None = Timeout ohne Zeile
  }
  pub struct SerialLink;                       // serialport, Timeout 50 ms lesen / 500 ms schreiben, DTR an
  #[derive(Clone, Debug, serde::Serialize)] pub struct Hello { pub port: String, pub fw: String, pub proto: u32, pub time_ms: u64 }
  #[derive(Debug, PartialEq)] pub enum BoardError { Board(String), Timeout, Lost(String), TooOld(u32) }
  pub enum Event { Key { key: u8, down: bool } }
  pub struct Request { pub msg: serde_json::Value, pub reply: std::sync::mpsc::Sender<Result<serde_json::Value, BoardError>> }
  pub fn hello(link: &mut dyn Link, port: &str) -> Result<Hello, BoardError>;           // TooOld bei proto < 2
  pub fn serve(link: &mut dyn Link, requests: &std::sync::mpsc::Receiver<Request>,
               on_event: &mut dyn FnMut(Event)) -> BoardError;                          // läuft bis Fehler
  pub struct PortInfo { pub name: String, pub vid: Option<u16> }
  pub fn candidates(ports: &[PortInfo], full: bool) -> Vec<String>; // full: alle USB, 0x239A zuerst; sonst nur 0x239A
  pub fn needs_full_scan(known: &[String], now: &[String]) -> bool;  // true, wenn in `now` ein Port neu ist
  ```
  `serve`: liest Zeilen; `"event"`-Zeilen → `on_event`; liegt eine Anfrage an, schreiben und bis zur Zeile mit `"ok"` lesen (Ereignisse dazwischen weiterreichen), Timeout 1 s → `Timeout` an den Anfragenden, Verbindung bleibt; `ok:false` → `Board(error)`; Lese-/Schreibfehler → Rückgabe `Lost`.

- [ ] **Step 1: Write failing tests** mit `FakeLink` (Vec von Antwortzeilen, Fehler auf Wunsch): `hello_v2_ok`, `hello_v1_too_old` (proto 1 → `TooOld(1)`), `events_between_request_and_reply` (Zeilen: event, event, ok → zwei Events + ok-Antwort), `board_error_reply`, `request_timeout_keeps_serving`, `lost_on_read_error` (serve gibt `Lost` zurück, offene Anfrage bekommt `Lost`), `candidates_full_and_fast` (COM5 vid None, COM3 0x303A, COM13/14 0x239A → full `[COM13,COM14,COM3]`, fast `[COM13,COM14]`), `full_scan_when_port_appears` (known `[COM5]`, now `[COM5,COM14]` → true; now `[COM5]` → false; known `[COM5,COM14]`, now `[COM5]` → false).
- [ ] **Step 2: Run** `cargo test board` → FAIL.
- [ ] **Step 3: Implement** `board.rs` (+ `SerialLink` über `serialport::new(..).timeout(..)`, `write_data_terminal_ready(true)`; Schreib-Timeout über eigenen Timeout-Check in `write_all`, falls die Crate keinen getrennten bietet).
- [ ] **Step 4: Run** `cargo test board` → PASS.
- [ ] **Step 5: Commit** `git add desktop/src-tauri/src/board.rs && git commit -am "desktop: Board-Verbindung mit Ereignissen"`

### Task 5: PC-Aktionen (Rust)

**Files:**
- Create: `desktop/src-tauri/src/actions.rs`

**Interfaces:**
- Produces:
  ```rust
  #[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
  pub struct Action { pub kind: String, pub target: String, #[serde(default)] pub args: String, #[serde(default)] pub label: String }
  pub struct Actions { pub keys: std::collections::BTreeMap<String, Action> } // serde, Schlüssel "0".."8"
  pub fn load(path: &std::path::Path) -> Actions;       // fehlt → leer; kaputt → leer + Datei nach <name>.bak kopiert
  pub fn save(path: &std::path::Path, a: &Actions) -> std::io::Result<()>; // atomar: .tmp schreiben, umbenennen
  pub enum Launch { Exe { path: String, args: Vec<String> }, Shell(String) }
  pub fn plan_launch(a: &Action) -> Result<Launch, String>; // .exe → Exe (args per Leerzeichen, Anführungszeichen beachten); sonst Shell; leeres target → Err
  pub fn run(l: &Launch) -> Result<(), String>;          // Exe: std::process::Command; Shell: tauri_plugin_opener::open_path/open_url
  ```
- [ ] **Step 1: Write failing tests** (Tempdir via `std::env::temp_dir()` + eindeutiger Name): `load_missing_is_empty`, `load_corrupt_backs_up` (Datei `{bad` → leer, `.bak` existiert mit Inhalt `{bad`), `save_load_roundtrip`, `plan_exe_with_args` (`C:\\X\\a.exe`, args `--a "b c"` → `["--a","b c"]`), `plan_shell_for_lnk_url_folder` (`.lnk`, `https://…`, Ordnerpfad → `Shell`), `plan_empty_target_err`.
- [ ] **Step 2: Run** `cargo test actions` → FAIL.
- [ ] **Step 3: Implement** `actions.rs`.
- [ ] **Step 4: Run** `cargo test actions` → PASS.
- [ ] **Step 5: Commit** `git add desktop/src-tauri/src/actions.rs && git commit -m "desktop: PC-Aktionen"`

### Task 6: App-Verdrahtung (Rust): Worker, Befehle, Tray, Autostart

**Files:**
- Modify: `desktop/src-tauri/src/lib.rs`, `desktop/src-tauri/src/main.rs`
- Create: `desktop/src-tauri/src/app.rs` (Zustand + Worker)

**Interfaces:**
- Consumes: Tasks 3–5.
- Produces (Tauri-Befehle, Namen exakt): `get_state() -> State`, `set_config(config: Value)`, `set_action(key: u8, action: Option<Action>)`, `rescan()`, `get_autostart() -> bool`, `set_autostart(on: bool)`, `quit()`. `State = { connection: "searching"|"connected"|"too_old"|"lost", port: Option<String>, fw: Option<String>, time_ms_at: Option<(u64, u64)> /* (Board-time_ms, Unix-ms beim Empfang) */, config: Option<Value>, actions: Actions, dirty: bool }`.
  Ereignisse an die Oberfläche: `"state"` (ganzer `State` nach jeder Änderung), `"key"` (`{key, down}`).
- Worker-Thread: Schleife Suchen → `hello` → `get_config` → `serve`; nach `Lost` alle 2 s schnelle Suche, bei geänderter Portliste Vollsuche. `set_config` von der Oberfläche: Config im Zustand ersetzen, `Autosave::changed`; ein Timer-Thread (50 ms) ruft `poll` und schickt `set_config` mit `save:false` (Preview) bzw. `save:true` (Save) über den Anfrage-Kanal. Tastenereignis mit `host`-Taste und Eintrag in `actions` → bei `down` `plan_launch` + `run` in eigenem Thread; Fehler → Ereignis `"error"` mit Text.
- Tray: Symbol (App-Icon), Menü „Öffnen“ (Fenster bauen/fokussieren), „Beenden“ (`Autosave::flush` → ggf. synchron speichern, dann `exit`). `CloseRequested` → Fenster schließen lassen; `RunEvent::ExitRequested` mit `code == None` → `prevent_exit`. Fenster: `WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))`, Titel „MacroBoard“, 1100×720.
- Start: single-instance-Plugin zuerst (Callback = Fenster öffnen), autostart-Plugin mit Argument `--hidden`; ohne `--hidden` Fenster sofort öffnen.

- [ ] **Step 1: Implement** `app.rs` + `lib.rs` nach den Interfaces.
- [ ] **Step 2: Run** `cargo test` → alle bisherigen Tests PASS; `cargo clippy -- -D warnings` sauber.
- [ ] **Step 3: Verify am Board:** `cd desktop && npm run tauri dev` → Vorlagen-Oberfläche erscheint; in der Konsole der Rust-Seite (Log `eprintln!`) „verbunden COM14 circuitpython-0.2“; Board abstecken → „lost“, anstecken → nach ≤ 3 s wieder verbunden; Fenster schließen → Prozess bleibt, Tray-Symbol da; Tray „Öffnen“ → Fenster kommt; zweiter Start `npm run tauri dev` (bzw. die gebaute EXE zweimal) → nur Fokus, kein zweites Tray-Symbol; „Beenden“ → Prozess weg.
- [ ] **Step 4: Commit** `git add desktop && git commit -m "desktop: Worker, Befehle, Tray, Autostart"`

### Task 7: Oberflächen-Logik (TypeScript)

**Files:**
- Create: `desktop/src/lib/leds.ts`, `desktop/src/lib/leds.test.ts`, `desktop/src/lib/keys.ts`, `desktop/src/lib/keys.test.ts`, `tools/gen_led_vectors.py`, `desktop/src/lib/led_vectors.json` (generiert, eingecheckt)

**Interfaces:**
- Produces: `leds.ts`: `wheel(pos: number): RGB`, `frame(leds: Leds, t: number, pressed: boolean[]): RGB[]` – identisch zu `firmware/leds.py` (Python-`int()` = `Math.trunc`); `boardTime(nowMs: number, timeAt: [number, number]): number` → Sekunden der Board-Effekt-Uhr (`((boardMs + nowMs - recvMs) % 192000) / 1000`).
  `keys.ts`: `CODE_TO_HID: Record<string, number>` (KeyboardEvent.code → HID, alle Tasten 0x04–0x73 außer 0x32, Modifier 224–231: `ControlLeft`=224 … `MetaRight`=231), `HID_NAMES: Record<number,string>` (US-Namen, Modifier deutsch „Strg“, „Shift“, „Alt“, „Win“, „AltGr“=230), `CONSUMER: Record<number,string>` (233 Lauter, 234 Leiser, 226 Stumm, 205 Play/Pause, 181 Weiter, 182 Zurück, 402 Rechner), `comboLabel(codes: number[], layout?: Map<string,string>): string` (Modifier zuerst in Reihenfolge Strg, Shift, Alt/AltGr, Win; links/rechts zusammengefasst; Tasten über `layout.get(code)?.toUpperCase()` sonst `HID_NAMES`), `fits(codes: number[], code: number): boolean` (≤ 8 gesamt, ≤ 6 Nicht-Modifier, keine Doppelten).
- [ ] **Step 1: Generator** `tools/gen_led_vectors.py`: importiert `firmware/leds.py`, schreibt ~60 Fälle (alle 4 Effekte × Tempo 1/5/10 × t ∈ {0, 0.37, 2.4, 6, 191.9} × pressed mit/ohne × press_color mit/ohne) als `[{leds, t, pressed, out}]` nach `desktop/src/lib/led_vectors.json`. Ausführen.
- [ ] **Step 2: Write failing tests:** `leds.test.ts`: jeder Vektor → `frame` gleich `out` (bei `breathe` Toleranz ±1 pro Kanal wegen `cos`-Rundung); `boardTime` (timeAt `[191000, 1000]`, now 3000 → 1.0). `keys.test.ts`: `CODE_TO_HID.KeyA==4`, `Digit1==30`, `Enter==40`, `Escape==41`, `F13==104`, `ControlLeft==224`, `MetaLeft==227`, `AltRight==230`, Abbildung ist eindeutig (keine zwei Codes auf denselben HID); `comboLabel([224,225,41])` beginnt mit `"Strg+Shift+"`; `comboLabel([4], new Map([["KeyA","a"]]))=="A"`; `fits` lehnt 7. Nicht-Modifier, 9. Code und Doppelte ab.
- [ ] **Step 3: Run** `cd desktop && npm test` → FAIL.
- [ ] **Step 4: Implement** `leds.ts`, `keys.ts`.
- [ ] **Step 5: Run** `npm test` → PASS.
- [ ] **Step 6: Commit** `git add desktop/src/lib tools/gen_led_vectors.py && git commit -m "desktop: LED-Formel und Tastentabellen"`

### Task 8: Oberfläche „Neon dunkel“

**Files:**
- Create: `desktop/src/theme.css` (alle Variablen), `desktop/src/lib/store.ts`, `desktop/src/components/BoardView.svelte`, `KeyEditor.svelte`, `LedPanel.svelte`, `StatusPill.svelte`
- Modify: `desktop/src/App.svelte`, `desktop/src/main.ts`, `desktop/index.html`

**Interfaces:**
- Consumes: Tauri-Befehle/Ereignisse aus Task 6, `leds.ts`/`keys.ts` aus Task 7.
- Produces: `store.ts`: `state` (Svelte-Store, gespeist aus `get_state` + Ereignis `"state"`), `pressed` (boolean[9] aus Ereignis `"key"`), `updateConfig(fn: (c) => void)` (Kopie ändern → `invoke("set_config", {config})`), `setAction(key, action|null)`.

- [ ] **Step 1: Implement** nach Mockup A (`.superpowers/brainstorm/*/content/visual-style.html`, Karte „neon“): Kopfzeile mit Name + `StatusPill` („Live“ grün pulsierend wenn verbunden und `dirty`, „Gespeichert“, „Sucht Board …“, „Firmware zu alt – Board aktualisieren“, „Verbindung verloren“). `BoardView`: 3×3 Tasten mit Leuchten von unten in der Farbe aus `frame(leds, boardTime(...), pressed)` per `requestAnimationFrame`; Beschriftung: Kombination `comboLabel`, Medien `CONSUMER`, Programm `label` oder Dateiname, Nichts „—“; Symbol je Art (⌨ 🔊 🚀 —); Auswahl-Rahmen; gedrückte Taste kurz heller/skaliert. `KeyEditor` (rechts): Art-Umschalter (Kombination / Medientaste / Programm öffnen / Nichts). Kombination: „Aufnehmen“ (keydown/keyup auf `window`, `preventDefault`, `event.code` → `CODE_TO_HID`, fertig wenn alle losgelassen, Esc während Aufnahme gehört zur Kombination) + manueller Editor (Modifier-Chips, Tastenliste inkl. F13–F24) + „Leeren“. Programm: „Durchsuchen…“ (`@tauri-apps/plugin-dialog` `open` direkt aus der Oberfläche – ersetzt den `pick_file`-Befehl der Spec, spart Rust-Code; Filter keine), Feld für Adresse/Pfad, Feld Parameter, Feld Anzeigename; setzt Board-Taste auf `host` **und** `setAction`. `LedPanel`: Effekt-Segmente, Helligkeit/Tempo-Regler, 9 Farbfelder (`<input type="color">`), Drückfarbe + „keine“; Autostart-Schalter (`get_autostart`/`set_autostart`). Layout-Beschriftung: einmal `navigator.keyboard?.getLayoutMap()` laden.
- [ ] **Step 2: Run** `npm test` und `npm run build` → PASS/ok; `npm run check` (svelte-check) ohne Fehler.
- [ ] **Step 3: Verify mit Tom am Board:** Effekt im Abbild läuft synchron zum Board; Taste am Board drücken → leuchtet im Abbild; Taste 2 Strg+Shift+Esc aufnehmen → sofort aktiv (ohne Speichern), Board nach 3 s abstecken/anstecken → bleibt; Taste 7 „Programm öffnen“ mit Discord/Explorer → öffnet beim Drücken; Regler ziehen → Board folgt flüssig; Fenster schließen, Taste 7 drücken → Programm öffnet trotzdem (Tray).
- [ ] **Step 4: Commit** `git add desktop && git commit -m "desktop: Oberfläche Neon dunkel"`

### Task 9: Aufräumen, Paket, Abnahme

**Files:**
- Delete: `app/` (Qt-App inkl. Tests)
- Create: `desktop/README.md`; Modify: Haupt-`README` falls vorhanden, sonst `desktop/README.md` als Einstieg

- [ ] **Step 1: Qt-App entfernen** (`git rm -r app`), `python -m pytest firmware tools -q` → PASS.
- [ ] **Step 2: README:** Voraussetzungen (Rust, Node, WebView2), `npm install`, `npm run tauri dev`, `npm run tauri build` (Installer unter `desktop/src-tauri/target/release/bundle/`), Firmware aufspielen (CIRCUITPY: `main.py`, `protocol.py`, `engine.py`, `leds.py`, `icons.py`, `boot.py`, `lib/`), Prüfskript.
- [ ] **Step 3: Build:** `cd desktop && npm run tauri build` → EXE/Installer entsteht; Größe EXE notieren (Ziel ~10 MB).
- [ ] **Step 4: Verify (Tom):** Installer ausführen, App startet, Autostart an, PC neu anmelden → App im Tray ohne Fenster; RAM im Task-Manager bei geschlossenem Fenster notieren (Ziel < 50 MB, WebView2-Prozesse dürfen nicht mehr laufen); App beendet → `host`-Taste drücken → Board läuft weiter, andere Tasten funktionieren.
- [ ] **Step 5: Commit** `git add -A && git commit -m "Qt-App entfernt, README, Paket"`

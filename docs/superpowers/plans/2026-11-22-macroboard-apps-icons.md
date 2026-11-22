# MacroBoard Programme & Icons (Schritt 3) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Programme per Ziehen & Ablegen und aus der Startmenü-Liste belegen, echte Programm-Icons auf den Tasten, OLED-Icons aus der App (bis zu 9 Displays, dauerhaft auf dem Board).

**Architecture:** Firmware v3 speichert Icons als Dateien (`/icons/<n>.bin`), `boot.py` macht das Laufwerk für die Firmware beschreibbar (Update-Modus: Taste 1 beim Einstecken). Rust liefert Startmenü-Liste und Programm-Icons, merkt sich OLED-Bilder samt „Gesicht“ der Taste und schickt sie selbst. Die Oberfläche rendert die OLED-Bilder (Canvas → Dithering → Displayformat).

**Tech Stack:** wie Schritt 2; zusätzlich Rust-Crate `png` (Icon → PNG), `base64`; CircuitPython `binascii`, `storage`.

**Spec:** `docs/superpowers/specs/2026-11-22-macroboard-apps-icons-design.md`

## Global Constraints

- Branch `feature/apps-icons` von `feature/desktop-app`.
- Protokoll v3: `hello` zusätzlich `"proto":3`, `"displays":[…]`, `"update_mode":bool`; `set_icon {key, data}` (Base64, genau 360 Bytes), `clear_icon {key}`. Fehler `update_mode` beim Speichern im Update-Modus (Icon wird trotzdem angezeigt). App unterstützt v2 (ohne OLED) und v3.
- **Icon-Format (Ruling, weicht von „Format wie icons.py“ ab):** SSD1306-Seitenformat 72×40: 5 Seiten × 72 Spalten = 360 Bytes, Byte `page*72 + x`, Bit `y%8` (LSB = oberste Zeile der Seite), 1 = Pixel an. So kopiert die Firmware die Datei direkt in den Display-Puffer (~11 ms statt 575 ms pixelweise).
- Darstellung: Ruhe = dunkler Hintergrund, leuchtendes Symbol; Drücken = `invert()` (kein Neuzeichnen).
- Displays: Mux-Kanal 0–7 = Taste 1–8, U10 direkt = Taste 9 (vor jedem U10-Zugriff Mux abschalten: `0x00` an 0x70).
- Update-Modus: Taste 1 (GP1) beim Start gedrückt → Laufwerk bleibt für Windows beschreibbar, LEDs pulsieren gelb, `update_mode:true`.
- OLED-Cache in Rust: `oled_icons.json` neben `actions.json`, je Taste `{face, data}`; `face` = kanonisches JSON (serde_json, Schlüssel sortiert) von `{entry, action}`; senden nur wenn `face` zur aktuellen Belegung passt, sonst `clear_icon`.
- Startmenü-Quellen: `%APPDATA%\Microsoft\Windows\Start Menu\Programs`, `%ProgramData%\Microsoft\Windows\Start Menu\Programs` (rekursiv, `.lnk`/`.url`), Filter-Wörter (Teilstring, ohne Groß/Klein): `uninstall`, `deinstall`, `readme`, `hilfe`, `help`; doppelte Namen einmal; alphabetisch.

## Review Focus

- Icon-Datei fehlt/kaputt/falsche Länge → Board startet, zeigt Tastennummer. Test Task 1.
- Update-Modus aktiv → App zeigt Hinweis, `set_icon` speichert nicht, Board läuft normal. Test Task 1 + Handtest Task 8.
- Anderes Board mit anderer Belegung angesteckt → nie falsches Icon (Gesicht passt nicht → `clear_icon`). Test Task 4.
- Startmenü mit Hunderten Einträgen → Liste sofort da, Icons erst beim Sichtbarwerden. Handtest Task 7.
- Ziehen mehrerer Dateien / Ablegen neben dem Board → erste Datei bzw. nichts. Test Task 6 (Treffer-Funktion).

---

### Task 1: Firmware v3 – Protokoll, Icon-Dateien, Update-Modus (Logik)

**Files:** Modify `firmware/protocol.py`, `firmware/test_protocol.py`, `firmware/boot.py`; Create `firmware/icons_store.py`, `firmware/test_icons_store.py`; Delete `firmware/icons.py` (alte feste Icons)

**Interfaces:**
- `protocol.handle_line(line, config, time_ms=0, icons=None)` – `icons` ist ein Objekt mit `displays` (Liste), `update_mode` (bool), `show(key, data)`, `save(key, data) -> bool` (False = Update-Modus), `clear(key)`. `hello` enthält `proto:3`, `fw:"circuitpython-0.4"`, `displays`, `update_mode` (ohne `icons`: `[]`, `false`).
- `icons_store.IconStore(root="/icons", fs_writable=True)` mit `path(key)`, `load(key) -> bytes|None` (None bei fehlend/Länge≠360/Fehler), `save(key, data) -> bool` (schreibt nur bei Änderung; False wenn nicht beschreibbar), `clear(key)`.
- [ ] Tests zuerst: `set_icon` gültig → `show` + `save` aufgerufen, Antwort ok; ungültiges Base64, Länge 359, Taste ohne Display, Taste 9 außerhalb 0–8 → Fehler; Update-Modus → `show` ja, Antwort `{"ok":false,"error":"update_mode"}`; `clear_icon`; `hello` v3. IconStore gegen temporären Ordner: fehlende/zu kurze Datei → None; gleiche Daten → kein Schreiben (mtime/Zähler); nicht beschreibbar → False.
- [ ] Implementieren (`binascii.a2b_base64`, nur CircuitPython-taugliche APIs), `boot.py`: Taste 1 prüfen → sonst `storage.remount("/", readonly=False)`; Datenkanal wie bisher. Run `python -m pytest firmware -q` → PASS. Commit.

### Task 2: Firmware – 9 Displays, schnelles Zeichnen, Fallback-Nummer, Update-LEDs

**Files:** Modify `firmware/main.py`

- [ ] `DirectBus` (Wrapper um `busio.I2C`, schreibt vor jedem `writeto`/`readfrom_into`/`writeto_then_readfrom` `b"\x00"` an 0x70) für U10; Displays auf Mux 0–7 + U10 probieren, `displays` = gefundene Tasten-Indizes.
- [ ] Icon anzeigen: `oled.buffer[1:] = data` (bzw. Puffer-Layout der Bibliothek prüfen) + `show()`; ohne Icon Tastennummer groß (`oled.text`, mehrfach skaliert oder 2× gezeichnet); Drücken weiter `invert()`.
- [ ] Update-Modus (aus `boot.py` per `microcontroller.nvm`-freiem Weg: `storage.getmount("/").readonly` → True heißt Update-Modus): alle LEDs gelb pulsierend, sonst normal.
- [ ] Handtest Prototyp: Start ohne Icons → Nummern 1–5; Konsole ohne Fehler; Zeitmessung Icon zeichnen < 30 ms. Commit.

### Task 3: Prüfskript v3

**Files:** Modify `tools/check_protocol.py`, `tools/macroboard_client.py`, `docs/protocol.md`
- [ ] `proto 3`, `displays` Liste, `update_mode` bool; `set_icon` (Schachbrett 360 Bytes) ok bzw. Fehler ohne Display; ungültige Länge/Base64 → Fehler; `clear_icon`. Gegen Prototyp (5 Displays) und Board 2 (keine) laufen lassen → 0 Fehler. Doku v3. Commit.

### Task 4: Rust – OLED-Cache und Versand

**Files:** Create `desktop/src-tauri/src/oled.rs`; Modify `app.rs`, `lib.rs`
**Interfaces:** `face_of(entry: &Value, action: Option<&Action>) -> String` (kanonisch); `OledCache::{load(path), save(path), set(key, face, data_b64), plan(displays: &[u8], config: &Value, actions: &Actions) -> Vec<(u8, Option<String>)>}` (Some = set_icon, None = clear_icon). Befehl `set_oled_icon(key: u8, entry: Value, action: Option<Action>, data: String)`. `State` bekommt `displays: Vec<u8>`, `update_mode: bool`.
- [ ] Tests: `face_of` unabhängig von Schlüsselreihenfolge; `plan` sendet passende, löscht unpassende, ignoriert Tasten ohne Display; Laden kaputter Datei → leer.
- [ ] `app.rs`: nach Verbinden (v3) und nach bestätigtem Save `plan` ausführen und `set_icon`/`clear_icon` schicken; Fehler `update_mode` → Zustand `update_mode`. Commit.

### Task 5: Rust – Startmenü-Liste und Programm-Icons (Agent)

**Files:** Create `desktop/src-tauri/src/programs.rs`; Modify `lib.rs`, `Cargo.toml`
**Interfaces:** `list_programs(roots: &[PathBuf]) -> Vec<Program{name, path}>`; Befehl `list_programs() -> Vec<Program>`; `icon_png(path: &str, size: u32) -> Option<Vec<u8>>` (Windows: `SHGetFileInfoW` mit `SHGFI_ICON|SHGFI_LARGEICON` bzw. `SHDefExtractIconW`, GDI → RGBA → `png`); Befehl `get_icon(path) -> Option<String>` (Daten-URL, im Speicher zwischengespeichert).
- [ ] Tests: Liste gegen Testordner (Filter, Doppelte, Sortierung, Unterordner, `.url`); `icon_png("C:\\Windows\\System32\\notepad.exe", 48)` beginnt mit PNG-Signatur; nicht existierender Pfad → None. Commit.

### Task 6: TypeScript – OLED-Rendering und Treffer-Test (Agent)

**Files:** Create `desktop/src/lib/oled.ts`, `oled.test.ts`, `desktop/src/lib/hit.ts`, `hit.test.ts`
**Interfaces:** `ditherToPages(gray: Uint8ClampedArray /*72*40, 0=schwarz*/): Uint8Array /*360*/` (Floyd-Steinberg, Schwelle 128, Seitenformat wie Global Constraints); `renderFace(face: {icon?: CanvasImageSource|string, text: string}): Promise<Uint8Array>` (Canvas 72×40: Icon 40×40 links, Text rechts max. 2 Zeilen; ohne Icon Text zentriert; Hintergrund schwarz); `toBase64(bytes)`; `keyAt(rects: DOMRect[], x, y): number | null`.
- [ ] Tests: ganz weiß → alle Bits 1, ganz schwarz → 0; einzelnes Pixel (x=3,y=10) → Byte `1*72+3` Bit 2; Länge 360; 50 %-Grau → etwa halbe Bits gesetzt (Dithering); `keyAt` innen/außen/Rand. Commit.

### Task 7: Oberfläche – Programmliste, echte Icons, Ziehen & Ablegen, OLED-Vorschau

**Files:** Modify `KeyEditor.svelte`, `BoardView.svelte`, `labels.ts`, `store.ts`, `+page.svelte`
- [ ] Applikationen-Reiter: Vorgaben oben, darunter Suchfeld + Liste aus `list_programs` (Icons per `get_icon`, erst bei Sichtbarkeit via IntersectionObserver).
- [ ] Board-Tasten zeigen echtes Icon (`get_icon(target)`) statt Emoji, wenn vorhanden.
- [ ] Ziehen & Ablegen: `getCurrentWebview().onDragDropEvent` → `keyAt` → Hervorhebung beim Überfahren, beim Ablegen Taste = host + Aktion (Ziel = erster Pfad, Name = Dateiname ohne Endung).
- [ ] OLED: für Tasten in `displays` nach jeder Gesichts-Änderung `renderFace` → `set_oled_icon`; Vorschau des Bildes klein auf der Taste (Pixel-Look); Hinweisleiste bei `update_mode`.
- [ ] `npm run check`, `npm test` grün; Handtest mit Tom. Commit.

### Task 8: Aufspielen, Paket, Abnahme

- [ ] Firmware auf Prototyp und Board 2 (Hinweis: ab jetzt Taste 1 beim Einstecken für Updates; dieses eine Mal ist das Laufwerk noch beschreibbar). Prüfskript auf beiden. README (Update-Modus!), Installer bauen. Handtests: Icons nach Abstecken erhalten, Update-Modus, fremdes Board ohne falsche Icons. Commit.

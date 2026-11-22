# MacroBoard: Desktop-App mit Live-Vorschau und Programmstart (Schritt 2)

Stand: 2026-11-22 · baut auf `2026-11-22-macroboard-konfiguration-design.md` (Schritt 1) auf

## Absicht

Die Qt-App aus Schritt 1 funktioniert, wirkt aber altmodisch und arbeitet mit „Speichern“. Tom will eine App, die sich modern anfühlt: Er sieht sein Board als Abbild, Effekte laufen dort live mit, jede Änderung wirkt sofort am echten Board. Zusätzlich soll eine Taste ein Programm (oder eine Datei, einen Ordner, eine Webseite) auf dem PC öffnen können.

Programme starten kann nur der PC. Deshalb wird die App zu einem Hintergrundprogramm im Tray, das mit Windows startet. Das Board meldet Tastendrücke, die App führt PC-Aktionen aus. Das ist auch die Grundlage für das spätere Soundboard.

Die Optik wird Tom später nochmals (per Artifact) umgestalten. Die Oberfläche muss daher leicht umzustylen sein, ohne die Logik anzufassen.

## Ziele

- **Desktop-App mit Tauri 2** (Rust-Backend, Web-Oberfläche), ersetzt die Qt-App komplett.
- **Stil „Neon dunkel“** (Mockup A): dunkler Hintergrund, Tasten mit RGB-Leuchten von unten, Akzentverlauf Violett→Pink, Seitenbereich halbtransparent. Farben, Abstände, Radien, Schatten ausschließlich über CSS-Variablen in einer Datei (`theme.css`).
- **Board-Abbild:** 3×3 Tasten wie am Board, je mit Symbol + Beschriftung der Belegung. Effekt läuft live (gleiche Formel wie Firmware). Gedrückte echte Tasten leuchten im Abbild auf (über Ereignisse vom Board). Klick auf Taste → Bearbeitung rechts.
- **Bearbeitung rechts:** Art wählen: Tastenkombination (Aufnehmen über physische Tastenposition + manueller Editor inkl. Win-Kombinationen und F13–F24), Medientaste, **Programm/Datei/Ordner/Webadresse öffnen** (Dateiauswahl oder Adresse, optionale Startparameter), Nichts. Darunter Beleuchtung (Effekt, Helligkeit, Tempo, Farbe pro Taste, Farbe beim Drücken/keine).
- **Sofort live:** jede Änderung geht sofort als Vorschau ans Board (`save:false`, gedrosselt ≤ 10/s). 2 s nach der letzten Änderung speichert die App automatisch dauerhaft (`save:true`). Beim Beenden mit offener Änderung sofort speichern. Statusanzeige: „Live“ / „Gespeichert“ / „Nicht verbunden“.
- **Hintergrund:** Tray-Symbol (Menü: Öffnen, Beenden), Fenster schließen = in den Tray, Autostart mit Windows (in der App abschaltbar), nur eine Instanz (zweiter Start holt das Fenster nach vorn).
- **Automatisch verbinden:** Board wird beim Start und nach Abstecken/Anstecken ohne Klick wiedergefunden.
- **Firmware/Protokoll v2:** neuer Tastentyp `host`, Ereignisse vom Board (siehe unten). Prüfskript erweitert.

## Nicht-Ziele

- Soundboard, Text-Makros, Tastenfolgen, Profile/Ebenen.
- Echte Programm-Icons aus `.exe` auslesen (vorerst Symbol nach Art: Programm/Datei/Ordner/Web).
- OLED-Icons konfigurieren.
- Installer signieren, Auto-Update.
- Linux-Paket und Linux-Tray testen (Code soll plattformneutral bleiben, getestet wird unter Windows).

## Anti-Ziele

- Board braucht die App für Kombinationen, Medientasten oder LEDs (die laufen weiter ohne App).
- Firmware hängt oder wird langsam, wenn die App nicht läuft (Ereignisse dürfen dann verloren gehen, die Hauptschleife darf nie blockieren).
- Optik und Logik verwoben, sodass die spätere Umgestaltung ein Neuschreiben bedeutet.
- App frisst im Hintergrund spürbar CPU/RAM (Ziel: < 50 MB RAM, ~0 % CPU bei geschlossenem Fenster).

## Randbedingungen

- Windows 11, WebView2, Visual Studio Build Tools, Node 24, Rust 1.100 (stable-msvc, mit Toms Erlaubnis installiert).
- Firmware bleibt CircuitPython 9.2.4; Module `protocol.py`/`engine.py`/`leds.py` weiter in CPython testbar.
- Board-Ports: CircuitPython-Datenkanal ist der zweite CDC-Port; Bluetooth-COM-Ports blockieren beim Öffnen → nur USB-Ports abfragen, VID 0x239A zuerst (wie Schritt 1).

## Ansätze (betrachtet)

| Ansatz | Vorteil | Nachteil |
|---|---|---|
| **Tauri 2 (gewählt)** | kleine EXE (~10 MB), wenig RAM im Tray, Tray/Autostart/Single-Instance als Plugins, Rust passt zur möglichen Rust-Firmware | Board-Client in Rust neu |
| Python + pywebview | Client/Tabellen aus Schritt 1 bleiben | EXE 50–80 MB, mehr RAM, PyInstaller-Fehlalarme |
| Electron | sehr verbreitet | schwer für eine Daueranwendung |
| Browser + Web Serial | keine Installation | kann keine Programme starten, kein Tray |

## Protokoll v2 (Änderungen gegenüber v1)

- `hello` antwortet mit `"proto":2`. Die App setzt ≥ 2 voraus und zeigt sonst „Firmware zu alt“.
- Neuer Tastentyp: `{"type":"host"}`. Das Board drückt dafür nichts, es meldet nur die Taste. Was passiert, weiß nur die App.
- **Ereignisse:** Bei jedem Wechsel jeder Taste (alle Typen) sendet das Board `{"event":"key","key":<0-8>,"down":true|false}` als eigene Zeile, aber nur, wenn der Datenkanal am PC geöffnet ist (`usb_cdc.data.connected`). Schreiben darf nie blockieren; passt die Zeile nicht in den Puffer, wird das Ereignis verworfen.
- Ereignisse können zwischen Anfrage und Antwort eintreffen. Antworten erkennt man an `"ok"`, Ereignisse an `"event"`. Die Reihenfolge der Antworten bleibt strikt.
- `hello` liefert zusätzlich `"time_ms"`: die aktuelle Effekt-Uhr des Boards (0–191999 ms). Die App rechnet daraus den Versatz, damit Regenbogen/Atmen im Abbild **im Gleichtakt** mit dem echten Board laufen. Die Firmware zählt die Effekt-Uhr dafür selbst hoch (`(eff + Δt) % 192000`) statt `ticks_ms % 192000` – das behebt nebenbei den Sprung ~65 s nach dem Start.
- Alles andere wie v1 (`get_config`, `set_config` mit `save`, Fehlerantworten, Limits).

## PC-Aktionen (nur in der App)

- Gespeichert in `%APPDATA%\MacroBoard\actions.json`: `{"keys": {"6": {"kind":"open","target":"C:\\…\\Discord.lnk","args":"","label":"Discord"}}}`. `kind` vorerst nur `open`; `target` = Pfad oder URL.
- Taste mit `host` auf dem Board + Eintrag in `actions.json` → bei `down` ausführen (einmal pro Druck, nicht beim Loslassen, kein Wiederholen beim Halten).
- Ausführen: `.exe` mit Parametern direkt starten; alles andere über die Windows-Shell öffnen („wie Doppelklick“). Fehler (Datei weg) → Hinweis in der App / Tray-Benachrichtigung, App läuft weiter.
- Wird eine Taste von `host` auf etwas anderes umgestellt, bleibt ihr `actions.json`-Eintrag ungenutzt liegen (kein Aufräumen nötig).

## App-Aufbau

```
desktop/
  src-tauri/        Rust: board.rs (Ports, Verbindung, Leser-Thread, Anfragen/Ereignisse),
                          actions.rs (actions.json, Ausführen), main.rs/lib.rs (Tray, Autostart,
                          Single-Instance, Befehle an die Oberfläche)
  src/              Svelte 5 + TypeScript + Vite
    theme.css       alle Design-Variablen (Neon dunkel)
    lib/leds.ts     Effekt-Formel, 1:1 wie firmware/leds.py
    lib/keys.ts     KeyboardEvent.code → HID-Code, Anzeigenamen, Medien-Codes
    lib/store.ts    Ansicht des Rust-Zustands (Svelte-Store), keine eigene Autosave-Logik
    components/     BoardView, KeyEditor, LedPanel, StatusPill …
tools/check_protocol.py   (Python bleibt, Client nach tools/ verschoben)
```

- **Zustand lebt in Rust (Entscheidung beim Entwurf):** Beim Schließen in den Tray wird das Fenster **zerstört** (WebView2 frei, sonst 80–150 MB im Hintergrund) und bei „Öffnen“ neu gebaut. Deshalb gehören Config, Verbindung, Autosave-Timer (2 s), Vorschau-Drosselung und „beim Beenden speichern“ ins Rust-Backend. Die Oberfläche ist nur Ansicht: sie holt beim Öffnen den Zustand und schickt Änderungen. RAM-Ziel < 50 MB gilt für den Hintergrundbetrieb ohne Fenster.
- **Port-Suche (Entscheidung beim Entwurf):** Beim Start, bei „Neu suchen“ und wenn ein neuer Port auftaucht: alle USB-Ports (0x239A zuerst). Das regelmäßige Neu-Suchen alle 2 s fragt nur Ports mit VID 0x239A ab, damit fremde Geräte (z. B. ESP32 an COM3, das beim Öffnen resettet) nicht ständig angefasst werden. Jeder Port mit Lese- **und Schreib-Timeout** (Lehre aus Schritt 1: die REPL-Konsole liest nicht, ihr Puffer läuft voll und Schreiben blockiert sonst endlos).
- **Rust ↔ Oberfläche:** Befehle `get_state`, `set_config(config)` (Vorschau), `save_config`, `set_action(key, action)`, `pick_file`; Ereignisse an die Oberfläche: `connection` (verbunden/Port/Firmware/getrennt), `key` (Taste gedrückt/losgelassen), `config` (nach Verbinden).
- **Autosave-Logik an einem Ort** (Rust, eigenes Modul mit Tests über eine Fake-Uhr), unabhängig von der Oberfläche.
- **Tasten aufnehmen:** `KeyboardEvent.code` (physische Position) → HID. Anzeige mit `navigator.keyboard.getLayoutMap()` (WebView2 kann das; Schweizer Layout zeigt dann „Z“ an der richtigen Stelle), Rückfall auf US-Namen.
- **Verbindung:** Leser-Thread liest Zeilen, verteilt Antworten an wartende Anfrage, Ereignisse an Oberfläche + Aktionen. Bei Fehler/Abstecken: alle 2 s neu suchen. Kein Klick nötig.

## Tests

- Rust: Unit-Tests für Zeilen-Verteilung (Antwort vs. Ereignis, Timeout, Abstecken) mit Fake-Port, `actions.json` lesen/schreiben/kaputt, Port-Reihenfolge.
- TypeScript (Vitest): `leds.ts` gegen **Testvektoren, die aus `firmware/leds.py` erzeugt werden** (gleiche Ausgabe für gleiche Eingaben), `keys.ts`-Abbildung, Autosave-Zeitverhalten (Fake-Timer).
- Firmware: bestehende pytest-Tests + neue für `host` und Ereignis-Erzeugung (Logik in `engine.py`/`protocol.py`, nicht in `main.py`).
- `tools/check_protocol.py`: `proto 2`, `host` wird angenommen. Ereignisse prüft ein Hand-Schritt (Taste drücken → Skript zeigt Ereignis).

## Ausgangslage

- Schritt 1 ist reviewt, die wichtigen Befunde sind behoben (Commit `5afa57d` auf `feature/konfiguration`). Offene Kleinigkeiten, die Schritt 2 mit erledigt: Effekt-Uhr-Sprung (siehe Protokoll v2), zwei gehaltene Medientasten (ConsumerControl hat nur einen Slot – in v2 dokumentieren, nicht ändern).
- Schritt 2 setzt auf dem Stand von Schritt 1 auf.

## Dem Umsetzer überlassen

- Aufteilung der Svelte-Komponenten, genaue Gestaltung im Rahmen von Mockup A.
- Tray-Symbol-Grafik, Fenstergröße, Animationen.
- Wahl der Rust-Crates (z. B. `serialport`, `tauri-plugin-autostart`, `tauri-plugin-single-instance`, `tauri-plugin-dialog`, `tauri-plugin-opener`).

# MacroBoard

Makro-Tastatur mit 9 Tasten, 9 RGB-LEDs und optionalen OLEDs auf Basis eines Raspberry Pi Pico (RP2040).

| Ordner | Inhalt |
|---|---|
| `firmware/` | CircuitPython-Firmware (Board) |
| `desktop/` | Desktop-App zum Einstellen (Tauri), siehe `desktop/README.md` |
| `tools/` | `check_protocol.py` (prüft eine Firmware gegen das Protokoll), Testvektor-Generator |
| `docs/protocol.md` | Protokoll zwischen App und Board (v11) |
| `pcb/` | Platinen-Renderings |

## Was die App kann

- **Board:** jede Taste belegen – Tastenkürzel, Medientasten, Programme/Webseiten, Text, Makros, Umschalt-Tasten; dazu Halten, Doppelt-Drücken und eine zweite Ebene.
- **Profile je Programm:** in der Profilleiste ein Profil anlegen und Programme zuordnen („App auswählen“ oder den Programmnamen eintippen, z. B. `photoshop.exe`). Steht das Programm im Vordergrund, gilt seine Belegung.
- **Licht:** Effekt fürs ganze Board mit eigenen Einstellungen je Effekt, Farbe je Taste, Effekt beim Drücken.
- **Auf Musik reagieren** (Reiter Licht): die LEDs folgen dem Ton, der am PC läuft – Quelle Kick, Bass, Kick+Bass oder Melodie, Empfindlichkeit, Beat-Farbe, „Mixer“ wechselt den Effekt passend zum Songteil. Status-Lichter wie „Mikro stumm“ bleiben sichtbar.
- **Muster:** eigene LED-Animation aus bis zu 24 Schritten (Farbe je Taste, Dauer, Überblenden, Pendeln, Verlauf), mit Vorlagen. Braucht Firmware 0.16.
- **OLEDs, Sounds, Ruhezustand** (Board aus bei gesperrtem PC oder ohne Eingabe) unter Optionen bzw. Sounds.

## Desktop-App bauen (Windows)

### Voraussetzungen

| Werkzeug | Installieren | Getestet mit |
|---|---|---|
| Visual Studio Build Tools mit „Desktopentwicklung mit C++“ | `winget install Microsoft.VisualStudio.2022.BuildTools` (im Installer den C++-Workload wählen) | 2022 |
| Rust (stable, MSVC) | `winget install Rustlang.Rustup` | 1.100 |
| Node.js ≥ 20 | `winget install OpenJS.NodeJS.LTS` | 24 |
| WebView2 | in Windows 11 enthalten | |
| Python 3 (nur für Tests und `tools/`) | `winget install Python.Python.3.13`, dann `pip install pytest pyserial` | 3.14 |

Nach dem Installieren ein neues Terminal öffnen, damit `cargo` und `npm` gefunden werden.

### Installer bauen

```
git clone https://github.com/DeadMonkey428/Macroboard.git
cd Macroboard/desktop
npm ci
npm run tauri build
```

Der erste Build dauert einige Minuten. Danach liegen zwei Installer bereit – einer reicht:

- `desktop/src-tauri/target/release/bundle/nsis/MacroBoard_<Version>_x64-setup.exe` (empfohlen)
- `desktop/src-tauri/target/release/bundle/msi/MacroBoard_<Version>_x64_en-US.msi`

Die Firmware aus `firmware/` wird in den Installer gepackt; die App bietet sie unter **Optionen → Board** zum Aufspielen an.

### Entwickeln

```
cd desktop
npm ci
npm run tauri dev
```

Startet die App mit Live-Neuladen der Oberfläche. Das ist ein Debug-Build: er braucht deutlich mehr Speicher und CPU als die installierte App. Mehr zum Aufbau in [`desktop/README.md`](desktop/README.md).

## Firmware aufspielen

1. Pico mit gedrückter BOOTSEL-Taste einstecken → Laufwerk `RPI-RP2`.
2. CircuitPython 9.2.4 (Raspberry Pi Pico, de_DE) als `.uf2` darauf ziehen → Laufwerk `CIRCUITPY`.
3. Aus `firmware/` kopieren: `boot.py`, `main.py`, `protocol.py`, `engine.py`, `leds.py`, `icons_store.py`, `files.py`, `font5x8.bin`, `settings.toml`, `lib/`. Keine `code.py` auf dem Board lassen (hat Vorrang vor `main.py`).
4. Board einmal ab- und anstecken (aktiviert den Datenkanal aus `boot.py`).
5. Prüfen: `python tools/check_protocol.py` → `0 Fehler`.

Danach geht jedes Update aus der App: **Optionen → Board → „Firmware aktualisieren“**. Das Board startet danach selbst neu; **grüne** LEDs = Update ok, **rote** = Fehler (alte Firmware läuft weiter).

### Update-Modus (Notfall)

Läuft die Firmware nicht mehr: Board abstecken, **Taste 1 halten** und einstecken – die LEDs pulsieren gelb, das Laufwerk `CIRCUITPY` ist dann für Windows beschreibbar. In der App „Firmware aktualisieren“ wählen: sie nennt das Laufwerk und kopiert nach Rückfrage direkt darauf. Danach ohne Taste 1 ab- und anstecken.

### OLED-Plätze

Welche Tasten ein Display haben, steht in `settings.toml` (`MACROBOARD_OLEDS = "1,2,3,4,5"`, Tastennummern 1–9) und lässt sich in der App unter Optionen → OLED-Displays setzen. **Nur bestückte Plätze eintragen:** einen leeren Kanal am Multiplexer (TCA9548A) anzusprechen legt alle Displays daran bis zum Abstecken lahm. Die Firmware läuft dann ohne diese Displays weiter.

Taste 9 (U10) hängt direkt am I²C-Bus, nicht am Multiplexer. Mit derselben Adresse `0x3C` wie die Mux-Displays empfängt U10 auch alles, was an ein Mux-Display geht (der gewählte Kanal ist mit dem Hauptbus verbunden) – es zeigt dann deren Bilder mit. Abhilfe in Hardware: U10 per Adress-Lötbrücke auf `0x3D` stellen; in `main.py` beim Anlegen des Displays für Taste 9 (`key == 8`) dann `addr=0x3D` verwenden.

## Tests

```
python -m pytest firmware tools -q
cd desktop && npm test && npm run check && cd src-tauri && cargo test
```

In Git Bash die Tests aus `D:/…` starten, nicht `d:/…` – sonst lädt Vitest sich doppelt und meldet „no tests“.
Nach Änderungen an `firmware/leds.py`: `python tools/gen_led_vectors.py` – die App-Vorschau muss Bild für Bild gleich rechnen.

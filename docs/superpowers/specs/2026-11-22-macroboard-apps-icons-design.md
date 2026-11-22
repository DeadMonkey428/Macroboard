# MacroBoard: Programme, echte Icons und OLED-Icons (Schritt 3)

Stand: 2026-11-22 · baut auf Schritt 2 (`2026-11-22-macroboard-desktop-app-design.md`, Protokoll v2) auf

## Absicht

Programme auf Tasten legen soll so bequem werden wie beim Stream Deck – und an einer Stelle bequemer: Tom sieht alle installierten Programme mit Suche, statt Pfade zu suchen. Jede Taste zeigt das echte Programm-Icon, in der App und – wo bestückt – auf dem OLED in der Taste. Heute zeigen die OLEDs feste Icons auf Taste 1–5, die nach dem Umbelegen nicht mehr stimmen.

## Ziele

1. **Ziehen & Ablegen:** `.exe`, Verknüpfung (`.lnk`/`.url`), Datei oder Ordner aus dem Explorer auf eine Taste im Board-Abbild ziehen → Taste wird „Applikation“ mit diesem Ziel, Anzeigename = Dateiname ohne Endung.
2. **Echte Icons:** Für Applikationen liefert das Backend das Windows-Icon des Ziels (Programm, Verknüpfung, Datei, Ordner). Anzeige auf der Taste im Board-Abbild und in den Listen. Webadressen und Vorgaben ohne eigenes Icon behalten ihr Symbol.
3. **Installierte Programme:** Reiter „Applikationen“ zeigt alle Programme aus dem Startmenü (Verknüpfungen aus dem Startmenü des Benutzers und aller Benutzer) mit Icon, alphabetisch, mit Suchfeld. Klick = Taste belegen. Die 8 Vorgaben aus Schritt 2 bleiben oben als Schnellwahl.
4. **OLED-Icons aus der App:** Die App erzeugt für jede Taste mit Display ein 72×40-Schwarzweiß-Bild aus dem Tasten-Icon (+ kurzer Beschriftung, wenn Platz) und schickt es ans Board. Das Board speichert es dauerhaft und zeigt es (beim Drücken invertiert, wie heute). Vorschau des OLED-Bilds in der App.

## Nicht-Ziele

- Store-/UWP-Apps aus `shell:AppsFolder` auflisten (Spotify/WhatsApp aus dem Store) – lassen sich weiterhin per Ziehen & Ablegen oder Durchsuchen belegen, sofern sie eine Verknüpfung haben.
- Programme fernsteuern (Plugins à la Stream Deck: Discord stummschalten, OBS-Szenen).
- Eigene Bilder als Tasten-Icon hochladen, Icon-Editor.

## Anti-Ziele

- Firmware-Update wird umständlich oder unklar (der Weg muss in README und App sichtbar sein).
- Board bootet nicht mehr oder verliert die Belegung, weil Icon-Dateien fehlen oder kaputt sind.
- App wird träge, weil beim Öffnen hunderte Icons synchron geladen werden.
- Flash-Verschleiß: Icons nur schreiben, wenn sie sich geändert haben.

## Entscheidungen (beim Entwurf getroffen)

- **Speicherort OLED-Icons (Toms Wahl: A):** Dateisystem des Boards, `/icons/<taste>.bin` (360 Bytes, 72×40, 1 Bit, zeilenweise, MSB zuerst – Format wie heute `icons.py`). Dafür macht `boot.py` das Laufwerk für die Firmware beschreibbar (`storage.remount("/", readonly=False)`) → für Windows nur lesbar.
- **Update-Modus:** **Taste 1 beim Einstecken gedrückt halten** → `boot.py` lässt das Laufwerk wie bisher für Windows beschreibbar (Firmware-Dateien kopieren möglich), Icons können dann nicht gespeichert werden. Die LEDs zeigen den Update-Modus an (alle Tasten gelb, langsam pulsierend), `hello` meldet `"update_mode":true`, die App zeigt einen Hinweis.
- **Displays:** 0,42"-OLED V1.1 (SSD1306, 72×40, Adresse 0x3C). Bis zu 9 – eins pro Taste: Mux-Kanäle 0–7 (U2–U9) = Taste 1–8, **U10 direkt am Pico-Bus = Taste 9** (Toms Plan). Weil U10 dieselbe Adresse 0x3C hat wie die Mux-Displays, schaltet die Firmware vor jedem Zugriff auf U10 alle Mux-Kanäle ab (ein Byte `0x00` an den TCA9548A, 0x70); jeder Mux-Zugriff wählt seinen Kanal ohnehin neu. Firmware prüft beim Start alle 9 Plätze und meldet die gefundenen in `hello` als `"displays":[0,1,2,3,4]`. Keine feste Annahme „Taste 1–5“.
- **OLED-Darstellung:** im Ruhezustand **dunkler Hintergrund, leuchtendes Symbol** (1 = Pixel an), beim Drücken per Hardware invertiert (`invert()`, kein Neuzeichnen – Neuzeichnen kostet ~0,6 s und verschluckt Tastendrücke, siehe Bugfix `0c7b8be`). Neuzeichnen nur beim Start und wenn ein neues Icon kommt.
- **Ohne gespeichertes Icon:** Firmware zeigt die Tastennummer groß in der Mitte (Schrift `font5x8.bin`, skaliert) – nie die alten festen Icons, die nicht zur Belegung passen.
- **Icons erzeugen in der App (Web-Oberfläche, Canvas):** Tasten-Icon (Programm-Icon, Emoji bzw. Kombinationstext) auf 72×40 zeichnen, in Graustufen umrechnen, Floyd-Steinberg-Dithering, 1 Bit. Layout: Icon links (40×40), Beschriftung rechts (bis 2 Zeilen, kleine Schrift); ohne Icon nur Text zentriert. Die Pixel-Umrechnung (Graustufen → Dithering → Bits packen) ist eine reine Funktion mit Tests.
- **Wer die Icons schickt (Toms Zustimmung):** Das Fenster ist meist zu (Tray, beim Schließen zerstört). Deshalb: Die **Oberfläche erzeugt** das 360-Byte-Bild, sobald sich das Gesicht einer Taste ändert (Belegung, Ziel, Anzeigename), und übergibt es mit einem **Fingerabdruck** (Hash über Tasten-Eintrag + Aktion + Beschriftung) an Rust. **Rust speichert** alle Bilder in `oled_icons.json` neben `actions.json` und **schickt sie selbst**: nach der Autosave-Pause (2 s) und nach jedem Verbinden – aber nur für Tasten, deren aktueller Fingerabdruck zum gespeicherten Bild passt (sonst `clear_icon`, damit an einem anderen Board nie ein falsches Icon erscheint). Fehlt ein Bild (z. B. Belegung am anderen PC geändert), zeigt das Board die Tastennummer, bis das Fenster das nächste Mal offen ist. Die Firmware schreibt die Datei nur, wenn sich der Inhalt unterscheidet.
- **Programm-Icons holen (Rust, Windows):** über die Shell (`IShellItemImageFactory` bzw. `SHGetFileInfo`) als PNG 48×48 (bzw. 256 für OLED-Qualität nicht nötig – 48 reicht), Ergebnis im Speicher zwischengespeichert (Schlüssel: Pfad). Kommt als Daten-URL an die Oberfläche.
- **Startmenü-Liste:** Rust liest `%APPDATA%\Microsoft\Windows\Start Menu\Programs` und `%ProgramData%\Microsoft\Windows\Start Menu\Programs` rekursiv (`.lnk`, `.url`), Name = Dateiname ohne Endung, doppelte Namen nur einmal, Deinstallations-/Hilfe-Verknüpfungen weg (Name enthält „Uninstall“, „Deinstall“, „Readme“, „Hilfe“/„Help“). Icons dieser Liste lädt die Oberfläche erst, wenn die Zeile sichtbar wird.
- **Ziehen & Ablegen:** Tauri-Ereignis für abgelegte Dateien liefert Pfade + Position; die Oberfläche bestimmt die Taste unter dem Mauszeiger und hebt sie während des Ziehens hervor. Mehrere Dateien → erste nehmen.

## Protokoll v3 (Änderungen gegenüber v2)

- `hello` → `"proto":3`, zusätzlich `"displays":[…]` (Tasten-Indizes mit OLED) und `"update_mode":bool`.
- Neuer Befehl `{"cmd":"set_icon","key":<0-8>,"data":"<Base64 von 360 Bytes>"}` → `{"ok":true}`. Board zeigt das Icon sofort und speichert es (nur wenn geändert). Fehler: Taste ohne Display, falsche Länge, ungültiges Base64, Update-Modus (dann `{"ok":false,"error":"update_mode"}`, Icon wird trotzdem angezeigt, aber nicht gespeichert).
- Neuer Befehl `{"cmd":"clear_icon","key":<0-8>}` → Icon-Datei löschen, Tastennummer anzeigen.
- App akzeptiert weiter `proto 2` (dann ohne OLED-Funktionen), `proto 1` bleibt „Firmware zu alt“.

## Tests

- Firmware (pytest, CPython): `set_icon`/`clear_icon`-Prüfung und -Antworten in `protocol.py` (Datei-Zugriff hinter einer kleinen Schnittstelle, im Test ein Fake), `hello` mit `displays`/`update_mode`.
- TypeScript (Vitest): Dithering + Bit-Packen (bekannte Eingaben → bekannte 360 Bytes; reines Weiß/Schwarz; Länge), Treffer-Test „welche Taste liegt unter Punkt x,y“.
- Rust: Startmenü-Liste (Filter, Doppelte, Sortierung) gegen einen Testordner; Icon-Cache; `set_icon`-Weitergabe.
- Prüfskript: `proto 3`, `set_icon` gültig/ungültig, `clear_icon`, Taste ohne Display → Fehler.
- Hand-Tests mit dem Prototyp (5 OLEDs) und Board 2 (ohne OLEDs).

## Dem Umsetzer überlassen

- Genaue Gestaltung der Programmliste und der OLED-Vorschau im Rahmen von „Neon dunkel“.
- Schriftgröße/Zeilenumbruch der OLED-Beschriftung.
- Wahl zwischen `IShellItemImageFactory` und `SHGetFileInfo`, solange `.exe`, `.lnk`, Dateien und Ordner ein Icon bekommen.

## Nachtrag (Toms Wünsche, freigegeben)

### Store-Apps in der Programmliste
- Quelle statt Startmenü-Ordnern: die Windows-Gesamtliste `shell:AppsFolder` (enthält Store-Apps wie WhatsApp/Spotify und alle Startmenü-Programme). Eine Liste, keine Doppelten, alphabetisch, Deinstallations-/Hilfe-Einträge weiterhin gefiltert.
- Ziel einer Taste: `shell:AppsFolder\<AppUserModelID>` (Start per ShellExecute). Icons für diese Ziele ebenfalls über die Shell.

### OLED-Plätze aus der App (Protokoll v4)
- `hello` zusätzlich `"oled_slots":[…]` (laut `settings.toml` konfigurierte Plätze; `displays` = davon tatsächlich gefundene).
- `{"cmd":"set_oled_slots","slots":[0,1,2,3,4]}` → Firmware schreibt `MACROBOARD_OLEDS` in `settings.toml` (übrige Zeilen bleiben), antwortet `{"ok":true}` und lädt sich danach neu. Fehler: ungültige Plätze, `update_mode`.
- App: Bereich „OLED-Displays“ mit 9 Häkchen + Warnhinweis (leerer Platz legt die Displays bis zum Abstecken lahm).

### Firmware-Update aus der App (Protokoll v4)
- `{"cmd":"write_file","path":"main.py","offset":0,"data":"<Base64, ≤ 1024 Bytes roh>"}` → `{"ok":true,"size":<Bytes in .new>}`. `offset 0` legt `<path>.new` neu an, sonst muss `offset` = aktuelle Größe sein.
- `{"cmd":"commit_files","files":[{"path":"main.py","size":123,"crc32":456}]}` → prüft alle `.new` (Größe, CRC32); nur wenn alle stimmen: alte Datei → `.bak`, `.new` → Datei; `{"ok":true}`, danach Neustart. Sonst Fehler, nichts wird ersetzt.
- Erlaubte Pfade: `main.py`, `boot.py`, `protocol.py`, `engine.py`, `leds.py`, `icons_store.py`, `files.py`, `font5x8.bin`, `lib/…` (keine `..`, kein absoluter Pfad). Nie `settings.toml`, `code.py`, `/icons`.
- Im Update-Modus: Fehler `update_mode` → App kopiert stattdessen direkt aufs dann beschreibbare Laufwerk CIRCUITPY (Notfallweg; ebenso für Boards mit Protokoll < 4, deren Laufwerk ohnehin beschreibbar ist).
- App bringt die Firmware-Dateien als Ressourcen mit, vergleicht `hello.fw` mit der mitgelieferten Version und bietet „Firmware aktualisieren“ mit Fortschritt an. CircuitPython selbst (`.uf2`) bleibt außen vor.

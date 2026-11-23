# Live-OLED – Design (kurz)

## Warum
Projekt 5 der Liste: Uhr, CPU, Lautstärke und Song auf den Tasten-Displays. Dazu soll die Mikro-Taste „STUMM“ zeigen.
Tom: „ohne nachfrage“, die Entscheidungen hier sind meine.

## Approaches
- **App rendert in Rust und schickt Bilder per `show_icon` (nur RAM)** (gewählt). Das läuft auch ohne Fenster im Tray und
  schont den Flash.
- Die Oberfläche rendert wie bei den Icons – verworfen: Im Tray gibt es kein Fenster, und die Uhr stünde still.
- Das Board rendert selbst – verworfen: CPU und Song kennt nur der PC. Ein Neuzeichnen per Text dauert ~575 ms.

## Design
- Firmware 0.11, ebenfalls Protokoll v8 (0.11 war noch nicht ausgeliefert):
  - `show_icon` mit `data` zeigt ein Bild, `data:null` zeigt wieder das gespeicherte Icon.
  - Trennt die App (DTR weg), zeigt jedes Display wieder sein gespeichertes Icon.
- Einstellung je Display-Taste im Tasten-Editor (Standard-Belegung): Bild (wie bisher) | Uhr | CPU | Lautstärke | Song.
  Gespeichert wird sie in oled_icons.json (`live`).
- Rust `oled_live.rs` rendert mit derselben 5×8-Schrift:
  - Uhr: HH:MM groß, Wochentag und Datum.
  - CPU / Lautstärke: großer Prozentwert mit Balken; „STUMM“, wenn der Lautsprecher stumm ist.
  - Song: Titel auf bis zu 3 Zeilen, Interpret.
  - Mikro-Taste, solange stumm: weiß hinterlegt „MIKRO STUMM“, automatisch.
- Werte:
  - Ortszeit: GetLocalTime.
  - CPU: GetSystemTimes, Mittel über 1 s.
  - Lautstärke: Audio-Thread.
  - Song: Windows-Mediensteuerung (WinRT) im eigenen Thread alle 2 s.
- Ein 250-ms-Takt schickt nur geänderte Bilder (die Uhr also einmal pro Minute). Nach `set_icon`/`clear_icon` und nach dem
  Verbinden wird das Live-Bild neu geschickt.
- Die Vorschau im Board-Abbild zeigt das Live-Bild (Ereignis `oled_live`).

## Weggelassen
Profil-eigene Icons (die Displays zeigen weiter die Standard-Belegung), Lauftext für lange Titel und eigene Widget-Layouts.

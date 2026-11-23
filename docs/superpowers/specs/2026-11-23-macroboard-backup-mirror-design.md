# Sicherung (Export/Import) und Soundboard ins Voice-Chat-Mikro – Design (kurz)

## Warum
Projekte 6 und 7 der Liste. Tom: „ohne nachfrage“, die Entscheidungen hier sind meine.

## Sicherung
- **Eine JSON-Datei** (gewählt) mit:
  - Board-Config (Tasten, Ebene 2, LEDs)
  - actions.json
  - Profile
  - oled_icons.json (Icons, eigene Designs, Live-Auswahl)
  - Sound-Bibliothek samt Audiodateien als Base64
- Verworfen: ein ZIP, weil es eine neue Abhängigkeit bräuchte.
- Mehrere Dateien – verworfen: Für ein zweites Board oder einen neuen PC soll es eine Datei sein.
- Import ersetzt alles, nach einer Rückfrage. Die Belegung geht wie eine Änderung über den Autosave ans Board, danach
  folgen die OLED-Bilder.
- Dateinamen aus der Sicherung müssen schlichte Namen sein, ohne Pfad und ohne `..`. Sonst wird die ganze Sicherung
  abgelehnt.
- Format-Version 1. Eine neuere Version wird abgelehnt.

## Soundboard ins Voice-Chat-Mikro
- **Zweites Ausgabegerät** (gewählt): Jeder Sound läuft zusätzlich auf einem wählbaren Gerät, zum Beispiel einem
  Voicemeeter-Eingang oder VB-Cable „CABLE Input“. Im Voice-Chat stellt man dann das passende virtuelle Mikro ein.
  Auf Toms PC ist Voicemeeter installiert.
- Ein eigener virtueller Treiber ist verworfen (Treiberentwicklung, Signatur).
- Fehlt das Gerät, läuft der Sound am Lautsprecher, und es erscheint der Hinweis „Läuft nur am Lautsprecher – …“.
- Die Einstellung liegt in sounds.json (`mirror`, der Gerätename). Wechselt das Gerät, werden laufende Sounds gestoppt.

## Weggelassen
Teil-Import (nur Sounds o. Ä.), eigene Lautstärke fürs Zweitgerät und das Mischen des eigenen Mikros. Das Mischen
übernimmt Voicemeeter.

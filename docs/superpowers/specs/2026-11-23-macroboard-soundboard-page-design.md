# Soundboard-Seite – Design (kurz)

## Warum
Bei vielen Sounds wird die Liste in der 360 px schmalen Seitenleiste endlos lang. Tom will viele Sounds auf einen
Blick sehen und schnell probehören – ein „kleines Soundboard“, nur lokale Wiedergabe.

## Approaches
- **A** Kacheln + Suche in der Seitenleiste – bleibt eng, 3 Kacheln pro Reihe.
- **B** Eigene Soundboard-Seite (wie „Einstellungen“), Seitenleiste nur noch zum Zuweisen. **Gewählt (Tom).**
- **C** Kompakte Liste mit Suche – kleinster Umbau, wirkt nicht wie ein Soundboard.

## Design
- **Header:** Button „🎵 Soundboard“ neben „⚙ Einstellungen“; `page` wird `"board" | "settings" | "sounds"`.
- **Seite Soundboard** (`Soundboard.svelte`):
  - Leiste: Suchfeld (filtert nach Name, ohne Groß/Klein), Sortierung „A–Z“ / „Neueste“ (Id = Zeitstempel),
    „+ Sounds hinzufügen“, „■ Alle stoppen“, Gesamtlautstärke.
  - Raster aus Kacheln (`auto-fill, minmax(150px, 1fr)`): Name, Abzeichen der Tasten, die ihn spielen („T3“).
    Klick auf die Kachel = abspielen / stoppen. Läuft er, leuchtet die Kachel.
  - ✎ auf der Kachel wählt sie zum Bearbeiten: eine Leiste zeigt Umbenennen, Lautstärke, Löschen.
  - Audiodateien aus dem Explorer auf die Seite ziehen → in die Bibliothek (auch mehrere).
- **Seitenleiste, Reiter „Sounds“** (`SoundLibrary.svelte` wird zum schlanken Wähler): Suchfeld, einzeilige Liste
  (○/● Name, ▶ probehören), Klick weist zu, Button „🎵 Soundboard öffnen“. Verwalten nur noch auf der Seite.
- **Backend:** `SoundPlayer::playing() -> Vec<String>` (Ids, die gerade laufen), Befehl `playing_sounds`.
  Die Seite fragt ihn alle 300 ms ab, solange sie offen ist.

## Weggelassen
Dauer-Anzeige, Kategorien, Favoriten – nachrüsten, wenn die Suche nicht reicht.

## Dem Umsetzer überlassen
Genaue Kachelgröße, Farben (bleiben in theme.css-Variablen, Tom gestaltet später per Artifact neu).

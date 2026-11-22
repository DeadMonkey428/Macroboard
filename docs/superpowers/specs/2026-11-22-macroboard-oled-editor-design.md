# MacroBoard: OLED-Editor und Icon-Bibliothek (Schritt 4)

Stand: 2026-11-22 · baut auf Schritt 3 auf (OLED-Icons aus der App, Protokoll v4). Umfang von Tom freigegeben.

## Absicht

Tom will das Bild auf jedem OLED selbst gestalten können: aus einer Icon-Bibliothek wählen, Text setzen, einzelne Pixel nachbessern oder ein eigenes Bild importieren – statt nur das automatisch erzeugte Bild zu bekommen.

## Ziele

- **Icon-Bibliothek Lucide** (ISC, ~1600 Icons, npm `lucide`, offline gebündelt), Auswahl mit Suche nach Namen.
- **OLED-Editor** (Vollbild-Dialog „OLED – Taste N“), geöffnet über „🖼 OLED bearbeiten“ im Tasten-Editor oder Klick auf die OLED-Vorschau einer Taste mit Display:
  - startet mit dem aktuellen Bild (eigenes Design, sonst automatisches Bild),
  - Icon: Lucide, Programm-Icon der Taste, Emoji oder importiertes Bild; Position (x, y) und Größe,
  - Text: bis 2 Zeilen, Größe, Ausrichtung (links/Mitte/rechts),
  - Pixel-Stift und Radierer auf dem vergrößerten 72×40-Raster (Klicken und Ziehen),
  - Invertieren, Pixel-Änderungen löschen, Bild importieren (PNG/JPG/SVG → Dithering),
  - Live-Vorschau im Editor (echtes 72×40, vergrößert, Pixel-Look).
  - „Speichern“ → Bild geht ans Board (dauerhaft); „Zurück auf automatisch“ verwirft das eigene Design.
- Ein **eigenes Design bleibt an der Taste**, auch wenn sich ihre Belegung ändert.

## Nicht-Ziele

- Live-Übertragung jeder Pinselbewegung aufs echte OLED (würde den Flash bei jedem Strich beschreiben). Aufs Board geht das Bild beim Speichern.
- Animationen, mehrere Seiten pro Display, Ebenen-Verwaltung über „Icon + Text + Pixel“ hinaus.
- Icon-Suche nach Stichwörtern/Kategorien (nur Name).

## Entscheidungen

- **Dokument je Taste** (`OledDoc`, JSON): `icon` (`{kind:"lucide",name}` | `{kind:"app"}` | `{kind:"emoji",char}` | `{kind:"image",dataUrl}` | `null`), `iconX`, `iconY`, `iconSize` (8–40 px), `text`, `textSize` (8–20 px), `align`, `invert`, `paint` (Base64 von 2880 Bytes: 0 = unverändert, 1 = Pixel an, 2 = Pixel aus). Das Bild = Icon + Text rendern → Dithering → `paint` anwenden → ggf. invertieren → Seitenformat.
- **Speicher (Rust):** `oled_custom.json` neben `actions.json`, je Taste `{doc, data}`. Eigenes Design hat Vorrang vor dem automatischen Bild; beim Abgleich mit dem Board gilt es unabhängig von der Belegung („Gesicht“ = `custom`). Befehl `set_oled_custom(key, doc | null, data | null)`; `null` = zurück auf automatisch. Zustand liefert `oled_custom: {key: doc}` an die Oberfläche.
- Das automatische Bild (Schritt 3) wird für Tasten mit eigenem Design nicht mehr erzeugt.

## Tests

- TypeScript: Paint anwenden/kodieren, Invertieren, Bits ↔ Seitenformat, Lucide-Suche, Dokument-Normalisierung (fehlende Felder → Standardwerte).
- Rust: Vorrang des eigenen Designs in `plan`, Laden/Speichern/Löschen von `oled_custom.json`.
- Handtest mit Tom am Prototyp.

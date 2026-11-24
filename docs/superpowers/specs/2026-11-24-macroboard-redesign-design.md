# MacroBoard – Redesign, Schritt 1 (Optik + Aufbau)

Vorlage: Claude-Design-Canvas „MacroBoard Redesign“ (https://claude.ai/artifact/9kveBg38nhWraGuL9DQW31).
Tom am 2026-11-24: „Erst Optik, dann Rest“, „Alle 5 Themes, wählbar“.

## Ziel
Die App sieht aus und ist aufgebaut wie der Prototyp – für alles, was sie heute kann. Keine neue
Board-/Rust-Funktion. Neue Funktionen des Prototyps kommen später als eigene Projekte.

## Drin
- **Themes**: Werkstatt (hell, Standard), Slate, Synth, Cyber, Sunset. Nur Variablen in `theme.css`,
  `data-theme` auf `<html>`, Auswahl unter Optionen → Darstellung, gemerkt in `localStorage`.
  Neue Variablen aus dem Prototyp: `--font-display --on-accent --plate* --cap-* --oled-bg --oled-ink --focus`.
- **Rahmen**: Navigationsleiste links (Board, Sounds, Optionen, Test, Status-Punkt), Kopfzeile mit
  Titel, Profil-Auswahl, „+ Profil“, „am Board: …“, Verbindungs-Pille. Profil-Zeile (Programme,
  Name, Löschen) nur bei eigenem Profil. Update-Modus-Banner, Fehler-Toast.
- **Board**: Ebene- und Gesten-Umschalter über dem Gerät (schalten, was alle 9 Tasten zeigen);
  Gerät mit Gehäuse, Tastenkappen, LED-Glühen (echte Effekt-Berechnung wie bisher), OLED-Vorschau,
  Badges H / 2×, Ablege-Zustand, gedimmt ohne Verbindung. Icons als SVG statt Emoji.
- **Editor unter dem Board**: Kopf (Tastenkappe, „Taste N“, Reiter Belegung / Licht).
  Belegung: links die drei Gesten als Felder, rechts Aktions-Kacheln + Editor der Art + Display.
  Licht: Effekt, Helligkeit, Tempo · Farbe der gewählten Taste + Mini-Board · Beim Drücken.
  Test-Modus ersetzt den Editor durch das Protokoll.
- **Sounds**, **Optionen** (Board, OLED-Displays, Sicherung, Darstellung, Autostart), **OLED-Editor**
  im neuen Look, gleiche Funktionen.

## Nicht drin (spätere Projekte)
Text-/Webseite-/System-/Umschalten-Tasten, Befehlspalette, Rückgängig, Sync-Anzeige, Kontextmenü,
Tasten tauschen, Konflikt-Warnung, Einrichtungs-Assistent, Firmware-Dialog mit Schritten,
Gesten-Zeiten, Ruhezustand, Einblendung, Tray-Menü, Profil-Export, Sound-Überlagerung, Makro-Aufnahme
am Stück.

## Ansatz
Gewählt: Prototyp-CSS als globale Klassen in `theme.css` (eine Quelle, wie im Prototyp benannt),
Komponenten behalten ihre Logik und bekommen das neue Markup. Verworfen: jede Komponente mit eigenem
gekapseltem CSS (dreifach doppelte Button-/Kachel-Stile) und ein UI-Framework (neue Abhängigkeit, passt
nicht zum Look).

## Meine Entscheidungen
- Fenster 1280×880 (min. 900×600); Tastengröße skaliert auch mit der Höhe, bei wenig Höhe scrollt die Seite.
- Profil-Auswahl bleibt ein natives `<select>` (Prototyp: eigenes Dropdown) – gleiche Funktion, weniger Code.
- Icons: kleines SVG-Sprite (Pfade aus dem Prototyp) als `Icon.svelte`; OLED-Bilder bleiben Emoji/Lucide wie bisher.
- Test-Knopf in der Leiste schaltet den Test-Modus (wie bisher der Kopfzeilen-Knopf) und zeigt das Board.

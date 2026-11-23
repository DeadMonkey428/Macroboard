# Tastendruck-Effekte – Design (kurz)

## Warum
Beim Drücken gibt es heute nur „Taste leuchtet in einer Farbe“. Die reaktiven Effekte (Nachglühen, Ripple) sind
Grundeffekte und ersetzen den Idle-Effekt. Tom will einen eigenen Druck-Effekt über jedem Grundeffekt.

## Approaches
- **Eigener Druck-Effekt über dem Grundeffekt** (gewählt, Tom: „tastendruck effekt erst“ auf den Vorschlag).
- Mehr reaktive Grundeffekte – verworfen: dann gäbe es Druck-Reaktion nur ohne Idle-Animation.

## Design
- `leds` bekommt `press_effect` und `press_dur`; `press_color` bleibt `[r,g,b]` oder `null`.
  - `press_effect`: `glow` (Leuchten, wie heute), `fade` (Nachglühen), `ring` (Lichtring läuft über das Board),
    `cross` (Taste + direkte Nachbarn), `flash` (ganzes Board), `off`.
  - `press_color: null` = **Bunt** (Farbe aus dem Farbrad, wechselt mit der Zeit und je Taste).
  - `press_dur` 1–10 → Ausklingzeit `press_dur × 0,25 s` (Standard 4 = 1 s).
- Gedrückt = voll an; ab dem **Loslassen** klingt der Effekt in `press_dur` aus. `since` je Taste zählt deshalb ab
  dem Loslassen (Firmware und App merken sich die Loslass-Zeit statt der Druck-Zeit).
- Grundeffekte `reactive` und `ripple` entfallen. Migration in `validate_leds` (gespeicherte Config, alte App):
  - `press_effect` fehlt → `off`, wenn `press_color` null war, sonst `glow`; `press_color` null → weiß.
  - Neuer Grundeffekt `dim` (Tastenfarben bei 8 %, wie der Grund der alten Effekte – Tom: „ja“).
  - `reactive` → Grundeffekt `dim` + `fade` (Farbe = alte Druckfarbe, sonst weiß).
  - `ripple` → Grundeffekt `dim` + `ring` (alte Druckfarbe, null bleibt null = Bunt, wie bisher der Regenbogen-Ring).
- Firmware `circuitpython-0.9`, Protokoll v6. `leds.ts` spiegelt die Formel, Testvektoren neu erzeugen.
- App: LedPanel bekommt „Beim Drücken“: Effekt-Auswahl, Farbe oder „Bunt“, Dauer. Bei Firmware < 0.9 ein Hinweis
  „Firmware aktualisieren“. Die Vorschau rechnet mit, alte Configs ohne `press_effect` liest sie wie die Migration.

## Weggelassen
Eigene Effekt-Stärke/Reichweite, Effekte pro Taste – nachrüsten, wenn gewünscht.

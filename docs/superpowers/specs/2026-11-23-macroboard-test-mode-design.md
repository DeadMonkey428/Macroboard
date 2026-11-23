# Test-Modus – Design (kleine Änderung)

**Warum:** Tom will Belegungen ausprobieren, ohne dass etwas passiert (Kombination wird nicht getippt, Programm nicht gestartet) – und sehen, was passiert *wäre*.

**Ziele:** Schalter in der App; Board sendet im Test-Modus keine HID-Tastendrücke/Medientasten; App startet keine Programme; Protokoll-Liste der simulierten Aktionen; nie versehentlich „stummes“ Board.
**Nicht-Ziele:** Test-Modus dauerhaft speichern; Simulation ohne Board.
**Anti-Ziel:** Board bleibt nach App-Ende stumm.

**Approaches**
- A (gewählt): Firmware-Schalter `set_test_mode` (nur im RAM) + App überspringt Programmstarts. Einzig wirksam, weil das Board die Kombinationen selbst als USB-Tastatur tippt.
- B: nur App-seitig – kann HID vom Board nicht abfangen, verworfen.

**Entscheidungen (mit Tom abgestimmt, 2026-11-23)**
- Protokoll v5, Firmware 0.8: `{"cmd":"set_test_mode","on":true|false}` → `{"ok":true,"test_mode":<bool>}`; `hello` meldet `test_mode`. Beim Einschalten alle Tasten loslassen.
- Board schaltet den Test-Modus selbst ab, sobald der Datenkanal am PC zu ist (DTR weg) und nach jedem Neustart.
- LEDs, OLED-Invertieren und Tastenereignisse laufen unverändert.
- App: Schalter „🧪 Test-Modus“ oben, deutlicher Hinweis solange an; Liste der letzten 20 Aktionen („Taste 3 → Shift+Win+S (simuliert)“) mit Uhrzeit. Firmware < v5: Schalter gesperrt mit Hinweis auf Update.

**Dem Umsetzer überlassen:** Platz/Optik der Liste (über theme.css-Variablen).

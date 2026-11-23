# Soundboard – Design (kleine Änderung)

**Warum:** Tom will per Taste Sounds abspielen – nur für sich, lokal, ohne externen Player („kleines Soundboard“).

**Ziele:** Taste spielt einen Sound aus einer kleinen Bibliothek; Bibliothek in der App verwalten; funktioniert auch im Tray-Betrieb.
**Nicht-Ziele:** Ausgabe in Voice-Chats/virtuelle Kabel, Ausgabegerät wählen, Schneiden/Effekte.
**Anti-Ziel:** Sound hängt am Fenster (im Tray still) oder Bibliothek geht kaputt, wenn das Original verschoben wird.

**Approaches**
- A (gewählt): Wiedergabe im Rust-Backend mit `rodio` 0.23 (eigener Audio-Thread, MP3/WAV/OGG/FLAC, Standard-Ausgabegerät).
- B: HTML-Audio im Fenster – verworfen, Fenster ist im Tray geschlossen.
- C: Windows `PlaySound` – verworfen, nur WAV und nur ein Sound gleichzeitig.

**Entscheidungen (mit Tom abgestimmt, 2026-11-23)**
- Tastenbelegung: Typ `host` (Board meldet nur den Druck, Firmware unverändert) + Aktion `{"kind":"sound","target":<Sound-ID>,"label":<Name>}`.
- Reiter „🔊 Sounds“ im Tasten-Editor: Sound wählen, Bibliothek verwalten (▶ Probehören, Lautstärke je Sound, umbenennen, löschen, hinzufügen per Dateiauswahl oder Drag & Drop). „■ Alle stoppen“ und Gesamtlautstärke.
- Dateien werden in `<App-Daten>/sounds/` kopiert; Bibliothek in `sounds.json`.
- Nochmal drücken, während der Sound läuft = stoppen. Verschiedene Sounds überlagern sich.
- OLED-Automatik: 🔊 + Name. Test-Modus: „Sound ‚X‘ abspielen (simuliert)“.
- Sound löschen → Tasten mit diesem Sound werden geleert.

**Dem Umsetzer überlassen:** ID-Schema, Optik.

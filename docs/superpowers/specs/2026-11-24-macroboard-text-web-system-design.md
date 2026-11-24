# Text-, Webseite- und System-Tasten

Teil 2 des Redesigns (Prototyp: Kacheln „Text“, „Webseite“, „System“). Alles läuft am PC als Host-Aktion,
die Firmware bleibt unverändert.

## Verhalten
- **Text** (`kind: "text"`, `target` = Text, `args` = `"enter"` oder leer): tippt den Text an der Cursor-Position
  (Unicode über SendInput, wie der Makro-Schritt Text), optional danach Enter.
- **Webseite** (`kind: "web"`, `target` = Adresse, `args` = `tab | window | app`):
  - `tab`: Standardbrowser.
  - `window`: neues Edge-Fenster.
  - `app`: Edge-App-Fenster ohne Leisten.
  - Eine Adresse ohne Schema bekommt `https://`.
- **System** (`kind: "system"`, `target` = ID):
  - `lock`: Sperren.
  - `sleep`: Energie sparen.
  - `desktop`: Desktop zeigen.
  - `taskmgr`: Task-Manager.
  - `screenoff`: Bildschirm aus.

## Bewusst weggelassen (meine Entscheidungen)
- **„Über Zwischenablage“ bei Text**: SendInput mit Unicode kann Umlaute und Emoji schon. Die Zwischenablage würde
  den Inhalt des Nutzers überschreiben.
- **„Herunterfahren“**: Ein versehentlicher Druck schaltet den PC ab, und es gibt keine Rückfrage.
- **„App lauter/leiser“**: braucht die Lautstärke je Programm (IAudioSessionManager2). Kommt später, wenn gewünscht.
- **„Neues Fenster“ und „App-Fenster“ öffnen Edge**: Edge ist auf jedem Windows 11 da. Der Standardbrowser kann diese
  Modi nicht einheitlich.

## Tests
- Rust: Startplan für web (alle Modi, Schema ergänzt), Zuordnung der System-IDs, unbekannte ID → Fehler.
- TS: keyFace/keyGlyph/describeAction/isAppEntry für die neuen Arten.

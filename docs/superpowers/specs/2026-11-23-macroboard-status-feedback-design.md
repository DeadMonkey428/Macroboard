# Rückmeldung PC → Board: Stumm-Taste mit Status-Licht – Design (kurz)

## Warum
Eine Taste soll zeigen, was am PC wirklich los ist – nicht nur, was sie gesendet hat. Erster Fall (Tom: „Stumm wäre
dann nur noch ein Umschalter“): Mikro stumm/an umschalten, die Taste leuchtet rot, solange es stumm ist.

## Approaches
- **App fragt Windows ab und schickt Status-Farben ans Board** (gewählt): Firmware bleibt dumm, die App kennt Belegung
  und Zustand. Später auch für Discord/OBS/Live-Daten nutzbar.
- Board fragt selbst – unmöglich (kein Zugriff auf Windows-Zustand).

## Design (von Tom freigegeben: rot = stumm, nur Windows-Mikro, OLED später)
- **Neue Aktion `{kind: "mic"}`** (Taste `host`), im Reiter „Medien“ als „🎤 Mikro stumm“. Drücken schaltet die
  Stummschaltung des Standard-*Kommunikations*-Mikros (eCapture/eCommunications – das nutzen Discord/Teams) um.
- **Status-Licht:** Mikro stumm → Mikro-Tasten rot `[255,0,0]`. Lautsprecher stumm (eRender/eConsole) → Tasten mit
  Medien-Code 226 („Stumm“) rot. Sonst kein Status. Status liegt über allen Effekten (auch Druck-Effekt).
- **Firmware 0.10, Protokoll v7:** `{"cmd":"set_status","colors":[null|[r,g,b] ×9]}` → `{"ok":true}`.
  Nur im RAM, gelöscht, wenn die App trennt (DTR weg). main.py legt die Farben nach `frame()` darüber.
- **App (Rust):** eigener Audio-Thread (besitzt COM), fragt alle 300 ms Mikro/Lautsprecher ab, Standardgerät jedes Mal
  neu (Headset ab/an); nimmt „umschalten“ per Kanal an und liest danach sofort neu. Der 50-ms-Timer rechnet die
  Status-Farben aus Belegung + Zustand und schickt sie nur bei Änderung – Cache wird beim Verbinden geleert, ab Protokoll 7.
- **Oberfläche:** Vorschau legt dieselben Status-Farben über das Effektbild. Test-Modus: Mikro wird nicht umgeschaltet.

## Weggelassen
OLED-Anzeige des Zustands (braucht einen schnellen, nicht gespeicherten Display-Weg → Projekt Live-OLED),
Discord/OBS-eigene Stummschaltung, wählbare Status-Farben.

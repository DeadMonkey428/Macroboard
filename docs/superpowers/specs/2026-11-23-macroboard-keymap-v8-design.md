# Profile, Ebene 2, Halten/Doppelt, Makros – Design (kurz)

## Warum
Tom: Profile je Programm „geil“, Makros „sehr geil“. Freigabe: „ohne nachfrage alles durchreissen“, die Detailentscheidungen
unten sind daher meine. Projekte 2–4 teilen dasselbe Tastenmodell und kommen deshalb mit **einer** Firmware
(0.11, Protokoll v8).

## Approaches
- **Board löst Gesten und Ebene auf, App wählt Profil und spielt Makros ab** (gewählt). HID-Kombis bleiben im Board, so gehen
  auch Win+L und Co. Fenster und Text kennt nur der PC.
- Alles in der App (Board nur „host“) – verworfen: SendInput kann kein Win+L, und Kombis liefen nur mit laufender App.
- Profil per `set_config save:false` – verworfen: `get_config` liefert den RAM-Stand, nach einem Neuverbinden würde das Profil
  zur Standard-Belegung und landete beim Autosave im Flash.

## Design
**Eintrag** (keys[i], layer[i]): wie bisher (`none|host|consumer|combo`) plus `layer` und optional `hold` / `double`. Das sind
schlichte Einträge ohne eigene Gesten. Ein `none` in hold/double fällt weg. Ein Eintrag ohne Gesten bleibt Byte für Byte gleich.
- Ohne Gesten: drückt sofort beim Runterdrücken, wie bisher (Lauter halten wiederholt).
- Mit `hold`: ab 400 ms halten → hold-Eintrag, solange gehalten. Früher losgelassen → Tippen.
- Mit `double`: zweiter Druck innerhalb 250 ms nach dem Loslassen → double-Eintrag. Sonst nach 250 ms Tippen.
- Getippt wird verzögert als kurzer Druck (drücken und gleich loslassen).
- `layer` (nur in keys, als Tippen oder Halten): Ebene 2 gilt, solange diese Taste gehalten wird. Eine leere Taste auf
  Ebene 2 fällt auf Ebene 1 durch.

**Config v8:** `layer` (9 Einträge) ist immer da, Standard 9× `none`. MAX_LINE und Speicherfenster steigen auf 4096; eine
Config, die gepackt nicht in 4096 Bytes passt, lehnt `set_config` ab.

**Slot-IDs** (Aktionen, Ereignisse): `3`, `3.hold`, `3.double`, `L3`, `L3.hold`, `L3.double`. `"3"` ist die bisherige ID, alte
actions.json bleiben gültig.

**Ereignis** `{"event":"fire","id":"L3.hold","type":"host"}` bei jeder aufgelösten Geste. Die App startet die Aktion nur bei
`type == host`. Der Test-Modus protokolliert diese Ereignisse. Unter v8 löst das rohe `key`-Ereignis keine Aktion mehr aus,
es dient nur noch der Vorschau.

**Profil:** `{"cmd":"set_profile","keys":[9],"layer":[9]}` bzw. `"keys":null`. Liegt nur im RAM (Mode.profile) und gewinnt über die
Config-Tasten. `get_config` sieht es nie. Es wird gelöscht, wenn die App trennt (DTR), wie Test-Modus und Status.

**Kurzdruck:** `{"cmd":"tap","codes":[..]}` oder `{"cmd":"tap","cc":n}`: das Board drückt und lässt los, im Test-Modus nicht.
Für Makros.

**App:**
- Profile in profiles.json: `{id, name, exes:[…], keys, layer, actions}`. Ein neues Profil ist eine Kopie der Standard-Belegung.
- Der Timer prüft das Vordergrundprogramm (exe-Name). Das eigene Fenster wird ignoriert, das letzte Profil bleibt also,
  solange man in MacroBoard bearbeitet.
- Bei Wechsel `set_profile`. Den Cache leert jedes Verbinden und jede Änderung am aktiven Profil.
- Mikro-Statuslicht, Fire-Aktionen und das Löschen von Sounds nutzen die aktive Belegung bzw. alle Belegungen.
- OLED-Icons bleiben bei der Standard-Belegung (set_icon schreibt Flash) – Profil-Icons kommen mit Live-OLED.

**Makro** = Aktion `{kind:"macro", steps:[…]}`, wobei ein Schritt einer von dreien ist:
- `{keys:[HID]}` → Board-`tap`.
- `{text:"…"}` → Windows-Unicode-Eingabe, unabhängig vom Tastaturlayout.
- `{wait:ms}` mit höchstens 10 s.

Höchstens 50 Schritte. Ein neuer Druck während eines laufenden Makros startet es nicht doppelt.

**Oberfläche:**
- Oben im Editor die Profil-Leiste: Standard oder Profile, neu/umbenennen/löschen und Programme mit „zuletzt aktiv: x.exe +“.
- Darunter Ebene 1/2.
- Im Tasten-Editor „Beim Tippen / Halten / Doppelt“.
- Neue Reiter „⇧ Ebene“ (nur Ebene 1) und „🧩 Makro“.
- Unter Firmware 0.11 ist all das gesperrt, mit Hinweis auf das Update.

## Weggelassen
LEDs und OLED je Profil, mehr als eine Zusatzebene, einstellbare Zeiten (Konstanten in engine.py), Makro-Aufnahme in Echtzeit.

# MacroBoard App

Tastenbelegung und Beleuchtung des MacroBoards einstellen. Läuft unter Windows und Linux.

## Installation

```
pip install -r app/requirements.txt
```

## Start

```
cd app
python -m macroboard_app
```

Die App sucht das Board automatisch (alle USB-Seriell-Ports, Antwort auf `hello`).
Ist es nicht da: anstecken und „Neu suchen“.

**Linux:** Der Benutzer braucht Zugriff auf serielle Ports:
`sudo usermod -aG dialout $USER` (Debian/Ubuntu) bzw. `uucp` (Arch), danach neu anmelden.

## Bedienung

- Kachel anklicken → Tastenkombination aufnehmen (auf der PC-Tastatur drücken) oder von Hand
  zusammenstellen (für Kombinationen, die das Betriebssystem abfängt: Win+D, Alt+Tab …, und F13–F24),
  Medientaste wählen oder „Nichts“.
- „Auf Board speichern“ schreibt alles dauerhaft aufs Board. „Verwerfen“ stellt den gespeicherten Stand wieder her.

## Tests

```
python -m pytest firmware app -q          # ohne Board
python tools/check_protocol.py            # gegen das angeschlossene Board
```

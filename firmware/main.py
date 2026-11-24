# MacroBoard Firmware (CircuitPython) – Protokoll v8, siehe docs/protocol.md
import time
import board
import busio
import digitalio
import microcontroller
import neopixel
import supervisor
import usb_cdc
import usb_hid

from adafruit_hid.keyboard import Keyboard
from adafruit_hid.consumer_control import ConsumerControl
import adafruit_tca9548a
import adafruit_ssd1306

import os
import storage

import files
import icons_store
import protocol
from engine import KeyEngine
from leds import frame

BUTTON_PINS = (board.GP1, board.GP2, board.GP3, board.GP4, board.GP5,
               board.GP6, board.GP7, board.GP8, board.GP9)
DEBOUNCE_MS = 10
LED_FRAME_MS = 20
TICKS_MASK = (1 << 29) - 1  # supervisor.ticks_ms läuft bei 2^29 über


def ticks_diff(a, b):
    return (a - b) & TICKS_MASK


# ---------------------------------------------
# OLEDs (optional): 0,42" 72x40 SSD1306 (0x3C) – Mux-Kanal 0–7 = Taste 1–8, U10 direkt = Taste 9
# ---------------------------------------------
WIDTH = 72
HEIGHT = 40
MUX_ADDR = 0x70
UPDATE_MODE = storage.getmount("/").readonly  # boot.py: Taste 1 beim Einstecken → Laufwerk gehört Windows


class DirectBus:
    """I²C für U10 (Taste 9): hat dieselbe Adresse wie die Mux-Displays → vor jedem Zugriff alle
    Mux-Kanäle abschalten, sonst antworten zwei Displays gleichzeitig."""

    def __init__(self, i2c):
        self.i2c = i2c

    def try_lock(self):
        if not self.i2c.try_lock():
            return False
        try:
            self.i2c.writeto(MUX_ADDR, b"\x00")
        except OSError:
            pass  # kein Mux bestückt → nichts abzuschalten (Sperre bleibt korrekt gehalten)
        return True

    def unlock(self):
        self.i2c.unlock()

    def writeto(self, *args, **kwargs):
        return self.i2c.writeto(*args, **kwargs)

    def readfrom_into(self, *args, **kwargs):
        return self.i2c.readfrom_into(*args, **kwargs)

    def writeto_then_readfrom(self, *args, **kwargs):
        return self.i2c.writeto_then_readfrom(*args, **kwargs)

    def scan(self):
        return self.i2c.scan()

    def probe(self, address):  # nutzt die eingebaute I2CDevice-Klasse zur Geräteerkennung
        return self.i2c.probe(address)


def show_number(oled, key):
    oled.fill(0)
    oled.text(str(key + 1), 28, 8, 1, size=3)  # ohne Icon: Tastennummer groß in der Mitte
    oled.show()


def show_icon(oled, data):
    # Icon liegt schon im Display-Format (Seiten × Spalten) → direkt in den Puffer, ~11 ms
    oled.buffer[1:] = data
    oled.show()


class Icons:
    """Brücke zwischen Protokoll (set_icon/clear_icon/set_oled_slots) und Displays, Icon-Dateien, settings.toml."""

    def __init__(self, oleds, slots):
        self.oleds = oleds  # Taste → SSD1306
        self.displays = sorted(oleds)
        self.slots = slots  # laut settings.toml konfiguriert (displays = davon gefunden)
        self.update_mode = UPDATE_MODE
        self.reload_pending = False
        self.store = icons_store.IconStore("/icons", not UPDATE_MODE)

    def set_slots(self, slots):
        try:
            with open("/settings.toml") as f:
                text = f.read()
        except OSError:
            text = ""
        text = icons_store.set_setting(text, "MACROBOARD_OLEDS", icons_store.format_oled_slots(slots))
        with open("/settings.toml", "w") as f:
            f.write(text)

    def show(self, key, data):
        oled_call(key, show_icon, data)

    def save(self, key, data):
        return self.store.save(key, data)

    def clear(self, key):
        self.store.clear(key)
        oled_call(key, show_number, key)

    def restore(self, key):
        """Gespeichertes Icon (oder die Nummer) wieder zeigen – nach einem Live-Bild."""
        data = self.store.load(key)
        if data:
            oled_call(key, show_icon, data)
        else:
            oled_call(key, show_number, key)


def oled_call(key, fn, *args):
    """Jeder OLED-Zugriff abgesichert: bei einem Fehler Bus-Sperre lösen und das Display weglassen.
    Sonst hielte die Mux-Bibliothek die Sperre und der nächste Zugriff würde ewig warten (Board hängt)."""
    oled = oleds.get(key)
    if oled is None:
        return False
    try:
        fn(oled, *args)
        return True
    except Exception as e:
        print("OLED an Taste", key + 1, "entfernt:", repr(e))
        try:
            i2c.unlock()
        except Exception:
            pass
        oleds.pop(key, None)
        if key in icons.displays:
            icons.displays.remove(key)
        return False


def bus_scan(i2c):
    while not i2c.try_lock():
        pass
    try:
        return i2c.scan()
    finally:
        i2c.unlock()


oleds = {}
# Nur Plätze mit Display ansprechen (settings.toml: MACROBOARD_OLEDS = "1,2,3,4,5"). Einen leeren
# Mux-Kanal auszuwählen legt den Multiplexer bis zum nächsten Stromzyklus lahm (am Prototyp gemessen).
try:
    slots = icons_store.parse_oled_slots(os.getenv("MACROBOARD_OLEDS", "1,2,3,4,5"))
except Exception as e:  # kaputte settings.toml darf den Start nie verhindern
    print("MACROBOARD_OLEDS unlesbar:", e)
    slots = []
# ponytail: OLEDs optional – Boards ohne Mux/Displays laufen ohne sie weiter.
# Wichtig: Die Mux-Bibliothek lässt bei einem I²C-Fehler in try_lock die Bus-Sperre stehen → jeder weitere
# Zugriff würde ewig warten und das Board hinge beim Start. Darum Mux vorher prüfen und nach Fehlern entsperren.
try:
    i2c = busio.I2C(scl=board.GP13, sda=board.GP12, frequency=400_000)
    found = bus_scan(i2c)
    print("I2C-Geräte:", [hex(a) for a in found])
    buses = []
    if MUX_ADDR in found:
        tca = adafruit_tca9548a.TCA9548A(i2c, MUX_ADDR)
        buses = [(ch, tca[ch]) for ch in slots if ch < 8]
    if 8 in slots:
        buses.append((8, DirectBus(i2c)))
    for key, bus in buses:
        try:
            oleds[key] = adafruit_ssd1306.SSD1306_I2C(width=WIDTH, height=HEIGHT, i2c=bus, addr=0x3C)
        except Exception:  # jedes Display-Problem: Platz überspringen, nie den Start verhindern
            try:
                i2c.unlock()  # falls die Bibliothek die Sperre nach dem Fehler hält
            except Exception:
                pass
    # Ein falsch angehakter leerer Platz kann den Mux bei der Suche lahmlegen. Dann alle Mux-Displays
    # weglassen statt beim ersten Zeichnen abzustürzen (Board bliebe sonst bei jedem Einstecken tot).
    if any(k < 8 for k in oleds):
        try:
            i2c.unlock()
        except Exception:
            pass
        try:
            mux_ok = MUX_ADDR in bus_scan(i2c)
        except Exception:
            mux_ok = False
        if not mux_ok:
            print("Multiplexer antwortet nicht mehr – leerer OLED-Platz angehakt? Mux-Displays weggelassen.")
            for k in [k for k in oleds if k < 8]:
                oleds.pop(k)
except (RuntimeError, ValueError, OSError) as e:
    print("OLEDs übersprungen:", e)
icons = Icons(oleds, slots)
file_writer = files.FileWriter("/", not UPDATE_MODE)  # Firmware-Update über den Datenkanal

# Rückmeldung per LED: grün = neue Firmware nach Update gestartet, rot = Fehler beim Update.
# (Farbe, bis clock_ms) – überdeckt den Effekt für ein paar Sekunden.
GREEN, RED, SIGNAL_MS = (0, 255, 0), (255, 0, 0), 3000
signal = None
if not UPDATE_MODE:
    try:
        os.remove("/" + files.UPDATE_MARKER)  # existiert nur direkt nach einem Update
        signal = (GREEN, SIGNAL_MS)
        print("Update erfolgreich – neue Firmware läuft.")
    except OSError:
        pass
for key in list(oleds):
    data = icons.store.load(key)
    if data:
        oled_call(key, show_icon, data)
    else:
        oled_call(key, show_number, key)
print("OLEDs an Taste:", [k + 1 for k in icons.displays], "Update-Modus" if UPDATE_MODE else "")

# ---------------------------------------------
# Config aus dem Dauerspeicher
# ---------------------------------------------
nvm = microcontroller.nvm
config = protocol.unpack(bytes(nvm[0:min(len(nvm), protocol.NVM_BYTES)]))

engine = KeyEngine()
pixels = neopixel.NeoPixel(board.GP16, 9, auto_write=False)
mode = protocol.Mode()  # Test-Modus, Status-Licht, Programm-Profil: nur im RAM, nach Neustart aus


def use_keys():
    """Programm-Profil vom PC gewinnt über die gespeicherten Tasten."""
    k = mode.profile or config
    engine.set_keys(k["keys"], k["layer"])


def apply(new):
    global config
    config = new
    use_keys()
    pixels.brightness = new["leds"]["brightness"] / 255


def store(cfg):
    data = protocol.pack(cfg)
    if bytes(nvm[0:len(data)]) != data:  # Flash nur schreiben, wenn sich etwas ändert
        nvm[0:len(data)] = data


apply(config)

# ---------------------------------------------
# Hardware
# ---------------------------------------------
buttons = []
for pin in BUTTON_PINS:
    b = digitalio.DigitalInOut(pin)
    b.direction = digitalio.Direction.INPUT
    b.pull = digitalio.Pull.UP
    buttons.append(b)

keyboard = Keyboard(usb_hid.devices)
consumer = ConsumerControl(usb_hid.devices)

power_led = digitalio.DigitalInOut(board.GP0)
power_led.direction = digitalio.Direction.OUTPUT
power_led.value = False

data_port = usb_cdc.data  # None, wenn boot.py seit dem letzten Reset nicht lief
if data_port is not None:
    data_port.timeout = 0
    data_port.write_timeout = 0.1  # nie lange blockieren, wenn am PC niemand liest
lines = protocol.LineBuffer()


def connected():
    return data_port is not None and data_port.connected  # nur wenn die PC-App zuhört (DTR)


def run(ops):
    """Schritte der Engine ausführen: Ereignis an die App, HID an den PC (nicht im Test-Modus)."""
    for op in ops:
        if op[0] == "fire":
            if connected():
                data_port.write(protocol.fire_event(op[1], op[2]))
            continue
        if mode.test:
            continue
        codes, cc = op[1], op[2]
        if op[0] == "press":
            if codes:
                keyboard.press(*codes)
            if cc is not None:
                consumer.press(cc)
        else:
            if codes:
                keyboard.release(*codes)
            if cc is not None:
                consumer.release()


def poll_serial():
    global signal
    n = data_port.in_waiting
    if not n:
        return
    for line in lines.feed(data_port.read(n)):
        if line is protocol.LineBuffer.TOO_LONG:
            data_port.write(protocol.error_response("line too long"))
            continue
        was_test, was_profile, was_sleep = mode.test, mode.profile, mode.sleep
        resp, new, save = protocol.handle_line(line, config, clock_ms % protocol.EFFECT_WRAP_MS, icons,
                                               file_writer, mode)
        if mode.test and not was_test:
            release_all()  # gerade gehaltene Tasten am PC loslassen
        if new is not None:
            apply(new)
            if save:
                store(new)
        elif mode.profile is not was_profile:
            use_keys()
        if mode.sleep != was_sleep:
            oled_power(not mode.sleep)
        taps, mode.taps = mode.taps, []  # erst leeren: ein HID-Fehler darf sie nicht beim nächsten Befehl wiederholen
        for codes, cc in taps:  # Kurzdrücke aus Makros – vor der Antwort, damit sie vor folgendem Text ankommen
            run([("press", codes, cc), ("release", codes, cc)])  # run() lässt sie im Test-Modus weg
        data_port.write(resp)
        if file_writer.failed:  # Update-Übertragung/-Prüfung fehlgeschlagen → rot blinken
            file_writer.failed = False
            signal = (RED, clock_ms + SIGNAL_MS)
        if icons.reload_pending or file_writer.reload_pending:
            reload_after_reply()


def reload_after_reply():
    """Nach set_oled_slots/commit_files: Antwort rausschicken, dann *echter* Neustart.
    Nicht supervisor.reload(): beim weichen Neustart läuft boot.py nicht, das Dateisystem ist danach für die
    Firmware schreibgeschützt → sie hielte sich für im Update-Modus (gelb) und könnte nichts speichern.
    (Am Prototyp beobachtet.) Der echte Neustart trennt USB kurz; die App verbindet sich von selbst neu."""
    try:
        data_port.flush()
    except Exception:
        pass  # Antwort geht im Zweifel verloren, neu gestartet wird trotzdem
    time.sleep(0.3)
    release_all()
    microcontroller.reset()


pressed = [False] * 9
changed_at = [0] * 9
released_at = [None] * 9  # clock_ms des letzten Loslassens: Druck-Effekte klingen ab da aus
last_frame = 0
last_tick = supervisor.ticks_ms()
clock_ms = 0  # eigene ms-Uhr ohne Überlauf: Tasten-Wiederholung und Effekt-Uhr

print("MacroBoard läuft (Protokoll v10).", "Datenkanal aktiv." if data_port else "Kein Datenkanal – Board einmal neu einstecken.")

def tick():
    global last_frame, last_tick, clock_ms, signal
    now = supervisor.ticks_ms()
    clock_ms += ticks_diff(now, last_tick)
    last_tick = now

    if data_port is not None:
        poll_serial()
        if not data_port.connected and (mode.test or any(mode.status) or mode.profile or mode.live or mode.sleep):
            mode.test = False  # App weg → nie ein unbemerkt „stummes“ Board
            mode.status = [None] * 9  # … kein veraltetes Status-Licht
            mode.profile = None  # … wieder die gespeicherte Belegung
            use_keys()
            for key in mode.live:  # … und keine stehengebliebene Uhr
                icons.restore(key)
            mode.live = set()
            if mode.sleep:  # … und nie ein dunkles Board ohne App
                mode.sleep = False
                oled_power(True)
            print("Test-Modus, Status, Profil, Live-OLED und Ruhezustand aus (Datenkanal geschlossen)")

    for i, btn in enumerate(buttons):
        state = not btn.value
        if state == pressed[i] or ticks_diff(now, changed_at[i]) < DEBOUNCE_MS:
            continue
        pressed[i] = state
        changed_at[i] = now
        if not state:
            released_at[i] = clock_ms
        if connected():
            data_port.write(protocol.key_event(i, state))
        # Engine läuft auch im Test-Modus (Zustand bleibt stimmig), nur der PC bekommt nichts
        run(engine.down(i, clock_ms) if state else engine.up(i, clock_ms))
        if i in oleds:
            # Hardware-Invertierung: ein I²C-Befehl (0 ms) statt Neuzeichnen (575 ms gemessen) –
            # sonst gingen schnelle Tastendrücke auf Tasten mit OLED verloren
            oled_call(i, lambda o, on: o.invert(on), state)

    run(engine.tick(clock_ms))  # Halten/Doppelt: abgelaufene Wartezeit auflösen
    for cc in engine.repeats(clock_ms):  # gehaltenes Lauter/Leiser erneut antippen
        if mode.test:
            continue
        consumer.release()
        consumer.press(cc)

    if ticks_diff(now, last_frame) >= LED_FRAME_MS:
        last_frame = now
        base = config["leds"]["brightness"] / 255
        if signal and clock_ms < signal[1]:  # Update-Rückmeldung: grün/rot pulsierend, gut sichtbar
            f = 0.4 + 0.6 * (1 - abs((clock_ms % 600) - 300) / 300)
            pixels.brightness = max(base, 0.4)
            pixels.fill(tuple(int(c * f) for c in signal[0]))
        elif signal:
            signal = None
            pixels.brightness = base
        if signal:
            pass
        elif mode.sleep:  # Ruhezustand: PC gesperrt oder inaktiv
            pixels.fill((0, 0, 0))
        elif UPDATE_MODE:  # Update-Modus deutlich anzeigen: alle Tasten gelb, langsam pulsierend
            f = 0.2 + 0.8 * (1 - abs((clock_ms % 2000) - 1000) / 1000)
            pixels.fill((int(255 * f), int(160 * f), 0))
        else:
            since = [1000.0 if p is None else (clock_ms - p) / 1000 for p in released_at]
            px = frame(config["leds"], (clock_ms % protocol.EFFECT_WRAP_MS) / 1000, pressed, since)
            pixels[:] = [px[i] if c is None else tuple(c) for i, c in enumerate(mode.status)]  # Status vom PC gewinnt
        pixels.show()



def oled_power(on):
    """Ruhezustand: Displays ab-/anschalten (Inhalt bleibt im Display-RAM)."""
    for key in list(oleds):  # oled_call entfernt ein ausgefallenes Display aus oleds
        oled_call(key, lambda o, on: o.poweron() if on else o.poweroff(), on)


def release_all():
    engine.reset()  # gehaltene Tasten/Gesten/Ebene vergessen – sonst hinge z. B. Ebene 2
    try:
        keyboard.release_all()
        consumer.release()
    except Exception:
        pass


# ponytail: ein Fehler (z. B. „USB busy“ bei schlafendem PC, wackliges OLED) darf das Board
# nie lahmlegen – melden, alle Tasten loslassen, weiterlaufen.
while True:
    try:
        tick()
    except Exception as e:
        print("Fehler in der Hauptschleife:", repr(e))
        release_all()
    time.sleep(0.001)

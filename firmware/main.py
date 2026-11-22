# MacroBoard Firmware (CircuitPython) – Protokoll v1, siehe docs/protocol.md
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

import icons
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
# OLEDs (optional): 72x40 SSD1306 an TCA9548A-Kanälen 0–4
# ---------------------------------------------
WIDTH = 72
HEIGHT = 40


def draw_icon_inverted(oled, icon_data, width, height, x_offset=0, y_offset=0):
    """Zeichnet ein 1-Bit-Icon (MSB-first) normal auf das OLED."""
    bytes_per_row = (width + 7) // 8
    for row in range(height):
        for col in range(width):
            bit = icon_data[row * bytes_per_row + (col // 8)] & (1 << (7 - (col % 8)))
            oled.pixel(x_offset + col, y_offset + row, 1 if bit else 0)
    oled.show()


def draw_icon(oled, icon_data, width, height, x_offset=0, y_offset=0):
    """Zeichnet ein 1-Bit-Icon (MSB-first) invertiert auf das OLED."""
    bytes_per_row = (width + 7) // 8
    for row in range(height):
        for col in range(width):
            bit = icon_data[row * bytes_per_row + (col // 8)] & (1 << (7 - (col % 8)))
            oled.pixel(x_offset + col, y_offset + row, 0 if bit else 1)
    oled.show()


icon_list = [icons.icon_calc, icons.icon_notepad, icons.icon_volume_up,
             icons.icon_volume_down, icons.icon_volume_mute]
displays = []
# ponytail: OLEDs optional – Boards ohne Mux/Displays laufen ohne sie weiter
try:
    i2c = busio.I2C(scl=board.GP13, sda=board.GP12, frequency=400_000)
    tca = adafruit_tca9548a.TCA9548A(i2c, 0x70)
    for i in range(len(icon_list)):
        oled = adafruit_ssd1306.SSD1306_I2C(width=WIDTH, height=HEIGHT, i2c=tca[i], addr=0x3c)
        draw_icon_inverted(oled, icon_list[i], WIDTH, HEIGHT)
        displays.append(oled)
        print("OLED Display {} initialisiert".format(i + 1))
except (RuntimeError, ValueError, OSError) as e:
    print("OLEDs übersprungen:", e)

# ---------------------------------------------
# Config aus dem Dauerspeicher
# ---------------------------------------------
nvm = microcontroller.nvm
config = protocol.unpack(bytes(nvm[0:protocol.MAX_LINE + 8]))

engine = KeyEngine()
pixels = neopixel.NeoPixel(board.GP16, 9, auto_write=False)


def apply(new):
    global config
    config = new
    engine.set_keys(new["keys"])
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


def poll_serial():
    n = data_port.in_waiting
    if not n:
        return
    for line in lines.feed(data_port.read(n)):
        if line is protocol.LineBuffer.TOO_LONG:
            data_port.write(protocol.error_response("line too long"))
            continue
        resp, new, save = protocol.handle_line(line, config, clock_ms % protocol.EFFECT_WRAP_MS)
        if new is not None:
            apply(new)
            if save:
                store(new)
        data_port.write(resp)


pressed = [False] * 9
changed_at = [0] * 9
pressed_at = [None] * 9  # clock_ms des letzten Drucks, für reaktive Effekte
inverted = [False] * len(displays)
last_frame = 0
last_tick = supervisor.ticks_ms()
clock_ms = 0  # eigene ms-Uhr ohne Überlauf: Tasten-Wiederholung und Effekt-Uhr

print("MacroBoard läuft (Protokoll v2).", "Datenkanal aktiv." if data_port else "Kein Datenkanal – Board einmal neu einstecken.")

def tick():
    global last_frame, last_tick, clock_ms
    now = supervisor.ticks_ms()
    clock_ms += ticks_diff(now, last_tick)
    last_tick = now

    if data_port is not None:
        poll_serial()

    for i, btn in enumerate(buttons):
        state = not btn.value
        if state == pressed[i] or ticks_diff(now, changed_at[i]) < DEBOUNCE_MS:
            continue
        pressed[i] = state
        changed_at[i] = now
        if state:
            pressed_at[i] = clock_ms
        if data_port is not None and data_port.connected:  # nur wenn die PC-App zuhört (DTR)
            data_port.write(protocol.key_event(i, state))
        if state:
            codes, cc = engine.down(i, clock_ms)
            if codes:
                keyboard.press(*codes)
            if cc is not None:
                consumer.press(cc)
        else:
            codes, cc = engine.up(i)
            if codes:
                keyboard.release(*codes)
            if cc is not None:
                consumer.release()
        if i < len(displays) and inverted[i] != state:
            inverted[i] = state
            (draw_icon if state else draw_icon_inverted)(displays[i], icon_list[i], WIDTH, HEIGHT)

    for cc in engine.repeats(clock_ms):  # gehaltenes Lauter/Leiser erneut antippen
        consumer.release()
        consumer.press(cc)

    if ticks_diff(now, last_frame) >= LED_FRAME_MS:
        last_frame = now
        since = [1000.0 if p is None else (clock_ms - p) / 1000 for p in pressed_at]
        pixels[:] = frame(config["leds"], (clock_ms % protocol.EFFECT_WRAP_MS) / 1000, pressed, since)
        pixels.show()



def release_all():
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

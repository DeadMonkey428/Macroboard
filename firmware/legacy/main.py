import time
import board
import digitalio
import neopixel
import usb_hid
import usb_cdc  # Zum Lesen von Serial-Befehlen
import supervisor
import busio

from adafruit_hid.keyboard import Keyboard
from adafruit_hid.keycode import Keycode
from adafruit_hid.consumer_control import ConsumerControl
from adafruit_hid.consumer_control_code import ConsumerControlCode

# Bibliotheken für Multiplexer & SSD1306-Display
import adafruit_tca9548a
import adafruit_ssd1306

# Icons (definiert in icons.py)
import icons

# ---------------------------------------------
# I2C und Multiplexer initialisieren
# ---------------------------------------------
i2c = busio.I2C(scl=board.GP13, sda=board.GP12, frequency=400_000)
tca = adafruit_tca9548a.TCA9548A(i2c, 0x70)

# Für die OLEDs: Verwende Kanal 0 bis 4
display_i2c  = tca[0]
display2_i2c = tca[1]
display3_i2c = tca[2]
display4_i2c = tca[3]
display5_i2c = tca[4]

# ---------------------------------------------
# SSD1306 Display initialisieren
# ---------------------------------------------
# Wir nutzen hier 72x40-Displays (bitte anpassen, falls nötig)
WIDTH = 72
HEIGHT = 40
icon_width = WIDTH
icon_height = HEIGHT

def draw_icon_inverted(oled, icon_data, width, height, x_offset=0, y_offset=0):
    """Zeichnet ein 1-Bit-Icon (MSB-first) normal auf das OLED."""
    bytes_per_row = (width + 7) // 8
    for row in range(height):
        for col in range(width):
            index = row * bytes_per_row + (col // 8)
            bit = 7 - (col % 8)
            if icon_data[index] & (1 << bit):
                oled.pixel(x_offset + col, y_offset + row, 1)
            else:
                oled.pixel(x_offset + col, y_offset + row, 0)
    oled.show()

def draw_icon(oled, icon_data, width, height, x_offset=0, y_offset=0):
    """Zeichnet ein 1-Bit-Icon (MSB-first) invertiert auf das OLED."""
    bytes_per_row = (width + 7) // 8
    for row in range(height):
        for col in range(width):
            index = row * bytes_per_row + (col // 8)
            bit = 7 - (col % 8)
            # Invertiert: Bit gesetzt -> Pixel 0, sonst Pixel 1
            if icon_data[index] & (1 << bit):
                oled.pixel(x_offset + col, y_offset + row, 0)
            else:
                oled.pixel(x_offset + col, y_offset + row, 1)
    oled.show()

# Annahme: display_i2c, display2_i2c, ... sowie WIDTH, HEIGHT, icon_width, icon_height
# und icons.icon_calc, icons.icon_notepad, etc. sind bereits definiert.

# Erstelle Listen der I2C-Kanäle und der zugehörigen Icons
display_i2c_list = [display_i2c, display2_i2c, display3_i2c, display4_i2c, display5_i2c]
icon_list = [
    icons.icon_calc,
    icons.icon_notepad,
    icons.icon_volume_up,
    icons.icon_volume_down,
    icons.icon_volume_mute
]

# Annahme: display_i2c, display2_i2c, ... sowie WIDTH, HEIGHT, icon_width, icon_height
# und icons.icon_calc, icons.icon_notepad, etc. sind bereits definiert.

# Erstelle Listen der I2C-Kanäle und der zugehörigen Icons
display_i2c_list = [display_i2c, display2_i2c, display3_i2c, display4_i2c, display5_i2c]
icon_list = [
    icons.icon_calc,
    icons.icon_notepad,
    icons.icon_volume_up,
    icons.icon_volume_down,
    icons.icon_volume_mute
]

# Array für die OLED-Objekte
displays = [None] * 5

# Initialisiere die Displays und zeichne die Icons in einem einzigen Loop (ohne zusätzliche Funktionsaufrufe)
for i in range(5):
    # Initialisierung des Displays
    oled = adafruit_ssd1306.SSD1306_I2C(width=WIDTH, height=HEIGHT, i2c=display_i2c_list[i], addr=0x3c)
    oled.fill(0)
    oled.show()
    
    # Direkte Zeichnung des Icons (1-Bit) pixelweise
    bytes_per_row = (icon_width + 7) // 8
    for row in range(icon_height):
        base = row * bytes_per_row
        for col in range(icon_width):
            index = base + (col // 8)
            bit = 7 - (col % 8)
            # Wenn das Bit gesetzt ist, zeichne Pixel 1, ansonsten 0
            pixel_value = 1 if (icon_list[i][index] & (1 << bit)) else 0
            oled.pixel(col, row, pixel_value)
    oled.show()
    
    displays[i] = oled
    print("OLED Display {} initialisiert".format(i+1))

# Array, das speichert, ob der jeweilige Zustand invertiert ist
inverted_state = [False] * len(displays)


# ---------------------------------------------
# GRUNDKONFIGURATION: Buttons & Neopixel
# ---------------------------------------------
NUM_LEDS = 9         # 9 Taster und 9 Neopixel
LED_PIN = board.GP16
BUTTON_PINS = [board.GP1, board.GP2, board.GP3,
               board.GP4, board.GP5, board.GP6,
               board.GP7, board.GP8, board.GP9]
BRIGHTNESS = 0.3
LOOP_DELAY = 0.005
LONG_PRESS_THRESHOLD = 0.7
REPEAT_INTERVAL = 0.1

# Aktionen für alle 9 Taster (Index 0–8)
ACTIONS = [
    ["app", "calc", False],                        # Button 1
    ["app", "notepad", False],                     # Button 2
    ["consumer", ConsumerControlCode.VOLUME_INCREMENT, True],   # Button 3
    ["consumer", ConsumerControlCode.VOLUME_DECREMENT, True],   # Button 4
    ["consumer", ConsumerControlCode.MUTE, False],   # Button 5
    ["consumer", ConsumerControlCode.SCAN_NEXT_TRACK, False], # Button 6
    ["consumer", ConsumerControlCode.SCAN_PREVIOUS_TRACK, False],# Button 7
    ["consumer", ConsumerControlCode.PLAY_PAUSE, False],          # Button 8
    ["app", "mspaint", False]                        # Button 9
]
RAINBOW_MODE = True

# Neopixel initialisieren
pixels = neopixel.NeoPixel(LED_PIN, NUM_LEDS, brightness=BRIGHTNESS, auto_write=False)

# Buttons initialisieren
buttons = []
for pin in BUTTON_PINS:
    b = digitalio.DigitalInOut(pin)
    b.direction = digitalio.Direction.INPUT
    b.pull = digitalio.Pull.UP
    buttons.append(b)

# HID-Objekte
keyboard = Keyboard(usb_hid.devices)
consumer = ConsumerControl(usb_hid.devices)

# Zustandsvariablen für die Taster (auch für Taster 1-5, die jetzt beide Aufgaben haben)
button_pressed = [False] * NUM_LEDS
press_time = [0.0] * NUM_LEDS
last_repeat_time = [0.0] * NUM_LEDS

# Power-LED an GP0 (blinkt)
power_led = digitalio.DigitalInOut(board.GP0)
power_led.direction = digitalio.Direction.OUTPUT
power_led_state = False
power_led.value = power_led_state

# Überschreibt wheel (für Neopixel) – identisch zur vorherigen Definition
def wheel(pos):
    if pos < 0 or pos > 255:
        return (0, 0, 0)
    if pos < 85:
        return (pos * 3, 255 - pos * 3, 0)
    elif pos < 170:
        pos -= 85
        return (255 - pos * 3, 0, pos * 3)
    else:
        pos -= 170
        return (0, pos * 3, 255 - pos * 3)

def open_windows_app(app_name):
    keyboard.press(Keycode.GUI)
    keyboard.press(Keycode.R)
    keyboard.release_all()
    time.sleep(0.05)
    for letter in app_name.upper():
        if hasattr(Keycode, letter):
            kc = getattr(Keycode, letter)
            keyboard.press(kc)
            keyboard.release(kc)
            time.sleep(0.01)
    keyboard.press(Keycode.ENTER)
    keyboard.release_all()

def perform_short_press(action):
    atype, aval, repeated = action
    if atype == "app":
        open_windows_app(aval)
    elif atype == "consumer":
        consumer.send(aval)
    else:
        print("Unbekannte Action:", atype)

def perform_repeated_action(action):
    atype, aval, repeated = action
    if atype == "consumer":
        consumer.send(aval)
    elif atype == "app":
        open_windows_app(aval)

# Serial-Kommandos auswerten
data_port = usb_cdc.data

def check_for_serial_commands():
    global RAINBOW_MODE, ACTIONS
    while data_port.in_waiting > 0:
        line = data_port.readline().strip().decode("utf-8", errors="ignore")
        if not line:
            continue
        print("Serial CMD:", line)
        parts = line.split()
        cmd = parts[0].upper()
        if cmd == "SET_ACTION":
            if len(parts) < 5:
                print("Fehler: Zu wenige Parameter")
                continue
            try:
                btn_index = int(parts[1])
                action_type = parts[2]
                action_value = parts[3]
                repeated_str = parts[4]
                repeated = (repeated_str.lower() == "true")
                if action_type == "consumer":
                    if hasattr(ConsumerControlCode, action_value):
                        action_value = getattr(ConsumerControlCode, action_value)
                    else:
                        print("Unbekannter ConsumerControlCode:", action_value)
                        continue
                ACTIONS[btn_index] = [action_type, action_value, repeated]
                print(f"ACTION[{btn_index}] geändert auf", ACTIONS[btn_index])
            except ValueError:
                print("Fehler: btn_index muss Zahl sein")
            except IndexError:
                print("Fehler: Button-Index ungültig")
        elif cmd == "SET_LED_MODE":
            if len(parts) < 2:
                continue
            mode = parts[1].upper()
            if mode == "RAINBOW":
                RAINBOW_MODE = True
            elif mode == "STATIC":
                RAINBOW_MODE = False
                if len(parts) == 5:
                    try:
                        r = int(parts[2])
                        g = int(parts[3])
                        b = int(parts[4])
                        for i in range(NUM_LEDS):
                            pixels[i] = (r, g, b)
                        pixels.show()
                    except ValueError:
                        print("Fehler bei Farbwerten")
                else:
                    print("Fehler: STATIC erfordert 3 Farbwerte (R G B)")
            else:
                print("Unbekannter LED_MODE:", mode)
        else:
            print("Unbekanntes CMD:", cmd)

print("Starte 9-Button-App mit konfigurierbaren Aktionen per Serial-Befehle.")
offset = 0

while True:
    now = time.monotonic()
    
    # 1) Serial-Befehle verarbeiten
    check_for_serial_commands()
    
    # 2) Power-LED: aktiv LOW – immer ausschalten
    power_led.value = False

    # 3) Neopixel Rainbow aktualisieren, falls aktiviert
    if RAINBOW_MODE:
        for i in range(NUM_LEDS):
            # Berechne den Pixelwert mithilfe der Lookup-Tabelle
            pixels[i] = wheel(((i * 256) // NUM_LEDS + offset) & 255)
        offset = (offset + 1) & 255

    # 4) Buttons abfragen und verarbeiten
    for i, btn in enumerate(buttons):
        state = not btn.value  # True, wenn gedrückt
        # Für die ersten 5 Taster: OLED-Visualisierung
        if i < len(displays):
            # Nur aktualisieren, wenn sich der Zustand ändert:
            if state and not inverted_state[i]:
                inverted_state[i] = True
                draw_icon(displays[i], icon_list[i], icon_width, icon_height, 0, 0)
            elif not state and inverted_state[i]:
                inverted_state[i] = False
                draw_icon_inverted(displays[i], icon_list[i], icon_width, icon_height, 0, 0)
        
        # Button-Debouncing und Aktionen
        if state:
            if not button_pressed[i]:
                button_pressed[i] = True
                press_time[i] = now
                last_repeat_time[i] = now
            # LED-Feedback: Setze den entsprechenden Neopixel auf Weiß
            pixels[i] = (255, 255, 255)
            # Wiederholte Aktion bei langem Druck, falls aktiviert
            if (now - press_time[i] >= LONG_PRESS_THRESHOLD) and ACTIONS[i][2]:
                if now - last_repeat_time[i] >= REPEAT_INTERVAL:
                    perform_repeated_action(ACTIONS[i])
                    last_repeat_time[i] = now
        elif button_pressed[i]:
            # Button wurde losgelassen
            button_pressed[i] = False
            if (now - press_time[i]) < LONG_PRESS_THRESHOLD:
                perform_short_press(ACTIONS[i])
    
    # 5) Neopixel aktualisieren, wenn Rainbow aktiv oder ein Button gedrückt ist
    if RAINBOW_MODE or any(button_pressed):
        pixels.show()
    
    time.sleep(LOOP_DELAY)

import board
import digitalio
import storage
import usb_cdc

# Update-Modus: Taste 1 beim Einstecken gedrückt halten → CIRCUITPY bleibt für Windows beschreibbar
# (Firmware-Dateien kopieren). Sonst darf die Firmware selbst schreiben (OLED-Icons unter /icons),
# und Windows sieht das Laufwerk nur lesend.
key1 = digitalio.DigitalInOut(board.GP1)
key1.pull = digitalio.Pull.UP
update_mode = not key1.value
key1.deinit()

if not update_mode:
    storage.remount("/", readonly=False)

# Konsole (REPL) und zusätzlicher Datenkanal für die PC-App
usb_cdc.enable(console=True, data=True)

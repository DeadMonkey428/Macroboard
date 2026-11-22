import usb_cdc
import usb_hid

# Beide CDC-Kanäle aktivieren:
# - console=True => REPL (Standard-Serieller-Port)
# - data=True    => zusätzlicher Daten-Port
usb_cdc.enable(console=True, data=True)
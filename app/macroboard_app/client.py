"""Verbindung zum MacroBoard über das JSON-Zeilenprotokoll (docs/protocol.md)."""
import json

import serial
import serial.tools.list_ports


class BoardError(Exception):
    """Das Board hat mit ok:false geantwortet."""


class ConnectionLost(Exception):
    """Port weg, Timeout oder unverständliche Antwort."""


class BoardClient:
    def __init__(self, port, serial_factory=serial.Serial, timeout=1.0):
        self.port = port
        try:
            # write_timeout: ein Port, der nicht liest (z. B. volle REPL-Konsole), darf nie blockieren
            self._ser = serial_factory(port, baudrate=115200, timeout=timeout, write_timeout=timeout)
        except (serial.SerialException, OSError) as e:
            raise ConnectionLost(str(e)) from e

    def send_raw(self, line, timeout=1.0):
        """Schickt `line` unverändert und liest genau eine Antwortzeile."""
        try:
            self._ser.reset_input_buffer()  # Reste einer früheren, verspäteten Antwort verwerfen
            self._ser.timeout = timeout
            self._ser.write(line)
            raw = self._ser.readline()
        except (serial.SerialException, OSError) as e:
            raise ConnectionLost(str(e)) from e
        if not raw.endswith(b"\n"):
            raise ConnectionLost("keine Antwort")
        try:
            reply = json.loads(raw)
        except ValueError as e:
            raise ConnectionLost("unverständliche Antwort") from e
        if not isinstance(reply, dict) or not isinstance(reply.get("ok"), bool):
            raise ConnectionLost("unverständliche Antwort")
        return reply

    def request(self, msg, timeout=1.0):
        reply = self.send_raw(json.dumps(msg).encode("utf-8") + b"\n", timeout)
        if not reply["ok"]:
            raise BoardError(reply.get("error") or "Fehler")
        return reply

    def hello(self):
        return self.request({"cmd": "hello"})

    def get_config(self):
        return self.request({"cmd": "get_config"})["config"]

    def set_config(self, config, save=True):
        self.request({"cmd": "set_config", "config": config, "save": save})

    def close(self):
        try:
            self._ser.close()
        except (serial.SerialException, OSError):
            pass


CIRCUITPYTHON_VID = 0x239A


def candidate_ports(infos):
    """Nur USB-Ports (Bluetooth-COM-Ports blockieren beim Öffnen), CircuitPython-Boards zuerst."""
    usb = [p for p in infos if p.vid is not None]
    return [p.device for p in sorted(usb, key=lambda p: p.vid != CIRCUITPYTHON_VID)]


def find_board(serial_factory=serial.Serial, ports=None):
    """Erster Port, der auf hello mit device=macroboard antwortet, sonst None."""
    if ports is None:
        ports = candidate_ports(serial.tools.list_ports.comports())
    for port in ports:
        try:
            c = BoardClient(port, serial_factory, timeout=0.5)
        except ConnectionLost:
            continue
        try:
            if c.request({"cmd": "hello"}, timeout=0.5).get("device") == "macroboard":
                return c
        except (BoardError, ConnectionLost):
            pass
        c.close()
    return None

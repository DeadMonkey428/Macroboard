import json

import pytest
import serial

from macroboard_client import BoardClient, BoardError, ConnectionLost, find_board

HELLO = {"ok": True, "device": "macroboard", "proto": 1, "fw": "test", "keys": 9}


class FakeSerial:
    """Antwortet mit vorbereiteten Zeilen; `fail_open`/`fail_write` simulieren abgesteckte Ports."""
    instances = {}
    replies = {}

    def __init__(self, port, baudrate=115200, timeout=None, write_timeout=None):
        self.write_timeout = write_timeout
        if FakeSerial.replies.get(port) == "fail_open":
            raise serial.SerialException("weg")
        self.port, self.timeout, self.written, self.closed = port, timeout, [], False
        self.fail_write = FakeSerial.replies.get(port) == "fail_write"
        self.queue = list(FakeSerial.replies.get(port) or [])
        FakeSerial.instances[port] = self

    def reset_input_buffer(self):
        pass

    def write(self, data):
        if FakeSerial.replies.get(self.port) == "blocked" and self.write_timeout is None:
            raise AssertionError("write ohne write_timeout würde hier ewig blockieren")
        if FakeSerial.replies.get(self.port) == "blocked":
            raise serial.SerialTimeoutException("Write timeout")
        if self.fail_write:
            raise serial.SerialException("abgesteckt")
        self.written.append(data)

    def readline(self):
        return self.queue.pop(0) if self.queue else b""

    def close(self):
        self.closed = True


@pytest.fixture(autouse=True)
def fresh():
    FakeSerial.instances, FakeSerial.replies = {}, {}


def client(*replies):
    FakeSerial.replies["COMX"] = list(replies)
    return BoardClient("COMX", serial_factory=FakeSerial)


def test_request_ok():
    c = client(b'{"ok": true, "x": 1}\n')
    assert c.request({"cmd": "hello"}) == {"ok": True, "x": 1}
    sent = FakeSerial.instances["COMX"].written[0]
    assert sent.endswith(b"\n") and json.loads(sent) == {"cmd": "hello"}
    assert c.port == "COMX"


def test_helpers():
    cfg = {"keys": [], "leds": {}}
    c = client(json.dumps(HELLO).encode() + b"\n", b'{"ok":true,"config":' + json.dumps(cfg).encode() + b"}\n",
               b'{"ok":true}\n')
    assert c.hello() == HELLO
    assert c.get_config() == cfg
    c.set_config({"leds": {}}, save=False)
    assert json.loads(FakeSerial.instances["COMX"].written[-1]) == \
        {"cmd": "set_config", "config": {"leds": {}}, "save": False}


def test_board_error():
    c = client(b'{"ok": false, "error": "x"}\n')
    with pytest.raises(BoardError, match="x"):
        c.request({"cmd": "nope"})


def test_timeout_and_unplug():
    with pytest.raises(ConnectionLost):
        client().request({"cmd": "hello"})
    FakeSerial.replies["COMY"] = "fail_write"
    with pytest.raises(ConnectionLost):
        BoardClient("COMY", serial_factory=FakeSerial).request({"cmd": "hello"})


def test_garbage_reply():
    for junk in (b"Traceback (most recent call last):\n", b"[1,2]\n", b'{"x":1}\n'):
        with pytest.raises(ConnectionLost):
            client(junk).request({"cmd": "hello"})


def test_send_raw():
    c = client('{"ok": false, "error": "ungültiges JSON"}\n'.encode())
    assert c.send_raw(b"{bad\n") == {"ok": False, "error": "ungültiges JSON"}
    assert FakeSerial.instances["COMX"].written == [b"{bad\n"]


def test_find_board_skips():
    FakeSerial.replies.update({"COM1": "fail_open", "COM13": [], "COM14": [json.dumps(HELLO).encode() + b"\n"]})
    c = find_board(serial_factory=FakeSerial, ports=["COM1", "COM13", "COM14"])
    assert c is not None and c.port == "COM14"
    assert FakeSerial.instances["COM13"].closed
    FakeSerial.replies["COM14"] = [b'{"ok":true,"device":"anderes"}\n']
    assert find_board(serial_factory=FakeSerial, ports=["COM1", "COM13", "COM14"]) is None
    assert FakeSerial.instances["COM14"].closed


def test_candidate_ports_usb_only_board_first():
    from types import SimpleNamespace as P
    from macroboard_client import candidate_ports
    infos = [P(device="COM5", vid=None), P(device="COM3", vid=0x303A),
             P(device="COM13", vid=0x239A), P(device="COM7", vid=None), P(device="COM14", vid=0x239A)]
    assert candidate_ports(infos) == ["COM13", "COM14", "COM3"]


def test_blocked_port_does_not_hang_search():
    # REPL-Konsole mit vollem Empfangspuffer: Schreiben blockiert -> muss per Timeout übersprungen werden
    FakeSerial.replies.update({"COM13": "blocked", "COM14": [json.dumps(HELLO).encode() + b"\n"]})
    c = find_board(serial_factory=FakeSerial, ports=["COM13", "COM14"])
    assert c is not None and c.port == "COM14"


def test_events_are_skipped_in_replies():
    c = client(b'{"event": "key", "key": 3, "down": true}\n', b'{"event": "key", "key": 3, "down": false}\n',
               b'{"ok": true, "x": 1}\n')
    assert c.request({"cmd": "hello"}) == {"ok": True, "x": 1}
    assert c.events == [{"event": "key", "key": 3, "down": True}, {"event": "key", "key": 3, "down": False}]

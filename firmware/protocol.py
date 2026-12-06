# MacroBoard Protokoll v10 – reine Logik ohne Hardware.
# Läuft in CircuitPython 9 und CPython: keine typing/dataclasses/copy, json ohne Keyword-Argumente.
import json

from leds import FX

KEY_COUNT = 9
MAX_LINE = 4096
NVM_BYTES = 4096  # microcontroller.nvm des RP2040 – gepackte Config muss hineinpassen
HELLO = {"ok": True, "device": "macroboard", "proto": 11, "fw": "circuitpython-0.16", "keys": 9}


class Mode:
    """Betriebsart nur im RAM (nie gespeichert): test = Tastendrücke nicht an den PC senden,
    status = Farben je Taste vom PC (z. B. Mikro stumm = rot), liegen über allen Effekten,
    profile = Tasten des Programm-Profils ({"keys", "layer"}) statt der Config-Tasten,
    taps = Kurzdrücke vom PC (Makros), main.py führt sie aus und leert die Liste,
    live = Tasten, deren OLED gerade ein Live-Bild vom PC zeigt (statt des gespeicherten Icons),
    sleep = Ruhezustand (PC gesperrt/inaktiv): LEDs aus, OLEDs abgeschaltet."""

    def __init__(self):
        self.test = False
        self.status = [None] * KEY_COUNT
        self.profile = None
        self.taps = []
        self.live = set()
        self.sleep = False
ICON_BYTES = 360  # 72×40, SSD1306-Seitenformat
EFFECT_WRAP_MS = 192000  # Effekt-Uhr läuft im Kreis; passt für alle Tempi ohne Sprung

EFFECTS = ("off", "static", "rainbow", "breathe", "wave", "spectrum", "comet", "plasma", "twinkle", "dim", "custom")
PRESS_EFFECTS = ("glow", "fade", "ring", "cross", "flash", "off")
PATTERN_STEPS = 24  # × ~83 Byte: lässt neben der Belegung genug von den 4 KB frei
WHITE = [255, 255, 255]
_MAGIC = b"MB\x01"


def default_config():
    keys = [{"type": "consumer", "code": c} if c else {"type": "none"}
            for c in (402, 0, 233, 234, 226, 181, 182, 205, 0)]
    leds = {"effect": "rainbow", "brightness": 77, "speed": 5,
            "colors": [[255, 255, 255] for _ in range(KEY_COUNT)],
            "press_color": [255, 255, 255], "press_effect": "glow", "press_dur": 4, "fx": {}}
    return {"keys": keys, "layer": [{"type": "none"} for _ in range(KEY_COUNT)], "leds": leds}


def _int(x, lo, hi, what):
    if type(x) is not int or not lo <= x <= hi:
        raise ValueError("%s muss eine Zahl %d-%d sein" % (what, lo, hi))
    return x


def _duration(x, what):
    if type(x) not in (int, float) or not 0 <= x <= 60:
        raise ValueError("%s muss zwischen 0 und 60 Sekunden liegen" % what)
    return round(x * 20) / 20


def _pattern_speed(x):
    if x is None:
        return 1
    if type(x) not in (int, float) or not 0.25 <= x <= 3:
        raise ValueError("leds.pattern_speed muss zwischen 0.25 und 3 liegen")
    return round(x * 20) / 20


def _choice(x, choices, default, what):
    if x is None:
        return default
    if x not in choices:
        raise ValueError("%s ungültig" % what)
    return x


def _bool(x, default, what):
    if x is None:
        return default
    if type(x) is not bool:
        raise ValueError("%s muss wahr oder falsch sein" % what)
    return x


def _list(x, what):
    if not isinstance(x, list):
        raise ValueError("%s muss eine Liste sein" % what)
    return x


def _entry(e, i, layer_ok=True):
    """Eintrag mit optionalen Gesten hold/double (schlichte Einträge; none fällt weg)."""
    out = _plain(e, i, layer_ok)
    if out["type"] == "layer":
        return out  # Ebenen-Taste ohne Gesten: verzögertes Tippen hielte Ebene 2 nur 0 ms
    for g in ("hold", "double"):
        if g in e:
            sub = _plain(e[g], i, layer_ok)
            if sub["type"] != "none":
                out[g] = sub
    return out


def _plain(e, i, layer_ok):
    if not isinstance(e, dict):
        raise ValueError("keys[%d] muss ein Objekt sein" % i)
    t = e.get("type")
    if t == "layer" and layer_ok:
        return {"type": "layer"}
    if t in ("none", "host"):  # host: Board drückt nichts, nur Ereignis an die PC-App
        return {"type": t}
    if t == "consumer":
        return {"type": "consumer", "code": _int(e.get("code"), 1, 1023, "keys[%d].code" % i)}
    if t == "combo":
        codes = [_int(c, 4, 231, "keys[%d].codes" % i) for c in _list(e.get("codes"), "keys[%d].codes" % i)]
        if not 1 <= len(codes) <= 8:
            raise ValueError("keys[%d].codes: 1-8 Codes" % i)
        if len(set(codes)) != len(codes):
            raise ValueError("keys[%d].codes: doppelte Codes" % i)
        if len([c for c in codes if c < 224]) > 6:
            raise ValueError("keys[%d].codes: max. 6 Tasten ohne Modifier" % i)
        return {"type": "combo", "codes": codes}
    raise ValueError("keys[%d].type unbekannt" % i)


def validate_keys(obj):
    if len(_list(obj, "keys")) != KEY_COUNT:
        raise ValueError("keys muss genau %d Einträge haben" % KEY_COUNT)
    return [_entry(e, i) for i, e in enumerate(obj)]


def validate_layer(obj):
    """Ebene 2: wie keys, aber ohne Ebenen-Taste."""
    if len(_list(obj, "layer")) != KEY_COUNT:
        raise ValueError("layer muss genau %d Einträge haben" % KEY_COUNT)
    return [_entry(e, i, False) for i, e in enumerate(obj)]


def _color(c, what):
    if len(_list(c, what)) != 3:
        raise ValueError("%s muss [r,g,b] sein" % what)
    return [_int(v, 0, 255, what) for v in c]


def _migrate(obj):
    """Config ohne press_effect (Firmware ≤ 0.8, alte App): Druckfarbe und reaktive Grundeffekte umdeuten."""
    obj = dict(obj)
    pc = obj.get("press_color")
    effect = obj.get("effect")
    if effect == "reactive":
        obj.update(effect="dim", press_effect="fade", press_color=pc or WHITE)
    elif effect == "ripple":
        obj.update(effect="dim", press_effect="ring")  # null bleibt Bunt (früher: Regenbogen-Ring)
    else:
        obj.update(press_effect="off" if pc is None else "glow", press_color=pc or WHITE)
    obj.setdefault("press_dur", 4)
    return obj


def validate_leds(obj):
    if not isinstance(obj, dict):
        raise ValueError("leds muss ein Objekt sein")
    # alte App schickt press_effect aus get_config mit zurück – reactive/ripple daher immer umdeuten
    if "press_effect" not in obj or obj.get("effect") in ("reactive", "ripple"):
        obj = _migrate(obj)
    if obj.get("effect") not in EFFECTS:
        raise ValueError("leds.effect unbekannt")
    colors = _list(obj.get("colors"), "leds.colors")
    if len(colors) != KEY_COUNT:
        raise ValueError("leds.colors muss genau %d Farben haben" % KEY_COUNT)
    if "press_color" not in obj:
        raise ValueError("leds.press_color fehlt")
    pc = obj["press_color"]
    out = {"effect": obj["effect"],
            "brightness": _int(obj.get("brightness"), 0, 255, "leds.brightness"),
            "speed": _int(obj.get("speed"), 1, 10, "leds.speed"),
            "colors": [_color(c, "leds.colors") for c in colors],
            "press_color": None if pc is None else _color(pc, "leds.press_color"),
            "press_effect": _press_effect(obj.get("press_effect")),
            "press_dur": _int(obj.get("press_dur"), 1, 10, "leds.press_dur"),
            "fx": _fx(obj.get("fx"))}
    out.update(_pattern_fields(obj))  # ponytail: kein {**…} – MicroPython kennt das nicht
    return out


def _pattern_fields(obj):
    """Eigenes Muster (v11): nur gesetzte Felder speichern – jedes Byte zählt in den 4 KB."""
    check = {"pattern": _pattern, "pattern_name": _pattern_name, "pattern_speed": _pattern_speed,
             "pattern_mode": lambda x: _choice(x, ("loop", "pingpong"), "loop", "leds.pattern_mode"),
             "pattern_transition": lambda x: _choice(x, ("cut", "fade"), "cut", "leds.pattern_transition"),
             "pattern_gradient": lambda x: _bool(x, False, "leds.pattern_gradient")}
    return {k: f(obj[k]) for k, f in check.items() if obj.get(k) is not None}


def _pattern_name(value):
    if value is None:
        return ""
    if not isinstance(value, str):
        raise ValueError("leds.pattern_name muss Text sein")
    return value.strip()[:24]


def _hex_colors(colors):
    """9 Farben als Text "rrggbb…" (54 Zeichen) – halb so groß wie [[r,g,b],…]."""
    return "".join("%02x%02x%02x" % tuple(c) for c in colors)


def _pattern(raw):
    if not isinstance(raw, list) or not 1 <= len(raw) <= PATTERN_STEPS:
        raise ValueError("leds.pattern muss 1-%d Schritte enthalten" % PATTERN_STEPS)
    out = []
    for i, step in enumerate(raw):
        if not isinstance(step, dict):
            raise ValueError("leds.pattern[%d] muss ein Objekt sein" % i)
        colors = step.get("colors")
        if isinstance(colors, str):
            colors = colors.lower()
            if len(colors) != 6 * KEY_COUNT or any(ch not in "0123456789abcdef" for ch in colors):
                raise ValueError("leds.pattern.colors muss 54 Hex-Zeichen haben")
        elif colors is not None:  # Firmware 0.15 speicherte Listen – beim Laden umwandeln
            if not isinstance(colors, list) or len(colors) != KEY_COUNT:
                raise ValueError("leds.pattern.colors muss 9 Farben enthalten")
            colors = _hex_colors([_color(c, "leds.pattern.colors") for c in colors])
        else:
            colors = _hex_colors([_color(step.get("color"), "leds.pattern.color")] * KEY_COUNT)
        out.append({"seconds": _duration(step.get("seconds"), "leds.pattern.seconds"), "colors": colors})
    return out


def _fx(raw):
    """Einstellungen je Effekt (leds.FX); Unbekanntes fällt weg, Fehlendes gilt als Standard."""
    if raw is None:
        return {}
    if not isinstance(raw, dict):
        raise ValueError("leds.fx muss ein Objekt sein")
    out = {}
    for effect, params in FX.items():
        if effect not in raw:
            continue
        given = raw[effect]
        if not isinstance(given, dict):
            raise ValueError("leds.fx.%s muss ein Objekt sein" % effect)
        vals = {}
        for name, (lo, hi, _d) in params.items():
            if name in given:
                vals[name] = _int(given[name], lo, hi, "leds.fx.%s.%s" % (effect, name))
        if vals:
            out[effect] = vals
    return out


def _press_effect(pe):
    if pe not in PRESS_EFFECTS:
        raise ValueError("leds.press_effect unbekannt")
    return pe


def merge_config(current, incoming):
    if not isinstance(incoming, dict):
        raise ValueError("config muss ein Objekt sein")
    keys = validate_keys(incoming["keys"]) if "keys" in incoming else current["keys"]
    leds = validate_leds(incoming["leds"]) if "leds" in incoming else current["leds"]
    if "leds" in incoming and isinstance(incoming["leds"], dict) and "fx" not in incoming["leds"]:
        leds["fx"] = current["leds"].get("fx", {})  # App ohne Effekt-Einstellungen: nichts verlieren
    if "layer" in incoming:
        layer = validate_layer(incoming["layer"])
    else:  # Config von Firmware ≤ 0.10 bzw. alte App: Ebene 2 bleibt bzw. ist leer
        layer = current.get("layer") or [{"type": "none"} for _ in range(KEY_COUNT)]
    # Kopie über JSON, damit die neue Config nichts mit `current` teilt.
    return json.loads(json.dumps({"keys": keys, "layer": layer, "leds": leds}))


def _dumps(obj):
    try:  # kompakt: passt mehr Belegung in die 4 KB
        return json.dumps(obj, separators=(",", ":"))
    except TypeError:  # ponytail: json ohne separators (ältere CircuitPython) – dann eben mit Leerzeichen
        return json.dumps(obj)


def pack(config):
    body = _dumps(config).encode("utf-8")
    return _MAGIC + len(body).to_bytes(2, "big") + body


def unpack(data):
    try:
        if bytes(data[:3]) != _MAGIC:
            raise ValueError("Kopf")
        n = int.from_bytes(bytes(data[3:5]), "big")
        body = bytes(data[5:5 + n])
        if len(body) != n:
            raise ValueError("Länge")
        return merge_config(default_config(), json.loads(body.decode("utf-8")))
    except Exception:  # ponytail: jeder kaputte Speicherinhalt -> Standard, nie Absturz
        return default_config()


class LineBuffer:
    """Sammelt Bytes vom seriellen Port und liefert vollständige Zeilen."""
    TOO_LONG = object()

    def __init__(self):
        self._buf = b""
        self._skip = False  # Rest einer zu langen Zeile bis zum nächsten \n verwerfen

    def feed(self, data):
        out = []
        self._buf += bytes(data)
        while True:
            i = self._buf.find(b"\n")
            if i < 0:
                if len(self._buf) > MAX_LINE:
                    if not self._skip:
                        out.append(LineBuffer.TOO_LONG)
                        self._skip = True
                    self._buf = b""
                return out
            line = self._buf[:i].rstrip(b"\r")
            self._buf = self._buf[i + 1:]
            if self._skip:
                self._skip = False
            elif len(line) > MAX_LINE:
                out.append(LineBuffer.TOO_LONG)
            elif line.strip():
                out.append(line)


def _resp(obj):
    return json.dumps(obj).encode("utf-8") + b"\n"


def error_response(text):
    return _resp({"ok": False, "error": text})


def key_event(i, down):
    return _resp({"event": "key", "key": i, "down": down})


def fire_event(slot, kind):
    return _resp({"event": "fire", "id": slot, "type": kind})


def _set_profile(msg, mode):
    if mode is None:
        raise ValueError("kein Profil möglich")
    if msg.get("keys") is None:
        mode.profile = None
        return
    mode.profile = {"keys": validate_keys(msg.get("keys")), "layer": validate_layer(msg.get("layer"))}


def _tap(msg, mode):
    if mode is None:
        raise ValueError("kein Kurzdruck möglich")
    if "cc" in msg:
        mode.taps.append(([], _int(msg["cc"], 1, 1023, "cc")))
        return
    e = _plain({"type": "combo", "codes": msg.get("codes")}, 0, False)
    mode.taps.append((e["codes"], None))


def _icon_key(msg, icons):
    key = msg.get("key")
    if type(key) is not int or icons is None or key not in icons.displays:
        raise ValueError("Taste ohne Display")
    return key


def _b64(data):
    if not isinstance(data, str):
        raise ValueError("data fehlt")
    try:
        import binascii
        return binascii.a2b_base64(data)
    except Exception:
        raise ValueError("data ist kein Base64")


def _set_icon(msg, icons):
    key = _icon_key(msg, icons)
    raw = _b64(msg.get("data"))
    if len(raw) != ICON_BYTES:
        raise ValueError("Icon muss %d Bytes haben" % ICON_BYTES)
    icons.show(key, raw)
    if not icons.save(key, raw):
        return error_response("update_mode")  # angezeigt, aber nicht gespeichert
    return _resp({"ok": True})


def _show_icon(msg, icons, mode):
    """Live-Bild nur anzeigen (nichts speichern); data null = wieder das gespeicherte Icon."""
    key = _icon_key(msg, icons)
    if mode is None or "data" not in msg:
        raise ValueError("data fehlt")
    if msg["data"] is None:
        icons.restore(key)
        mode.live.discard(key)
        return
    raw = _b64(msg["data"])
    if len(raw) != ICON_BYTES:
        raise ValueError("Icon muss %d Bytes haben" % ICON_BYTES)
    icons.show(key, raw)
    mode.live.add(key)


def _set_oled_slots(msg, icons):
    slots = sorted(_int(k, 0, KEY_COUNT - 1, "slots") for k in _list(msg.get("slots"), "slots"))
    if len(set(slots)) != len(slots):
        raise ValueError("slots: doppelte Plätze")
    if icons is None:
        raise ValueError("keine OLED-Unterstützung")
    if icons.update_mode:
        raise ValueError("update_mode")
    icons.set_slots(slots)
    icons.reload_pending = True
    return _resp({"ok": True})


def _file_cmd(cmd, msg, files):
    if files is None:
        raise ValueError("kein Dateizugriff")
    if cmd == "write_file":
        size = files.write(msg.get("path"), msg.get("offset"), _b64(msg.get("data")))
        return _resp({"ok": True, "size": size})
    files.commit(msg.get("files"))
    files.reload_pending = True
    return _resp({"ok": True})


def handle_line(line, config, time_ms=0, icons=None, files=None, mode=None):
    """-> (Antwortzeile, neue Config oder None, dauerhaft speichern?)
    icons: Objekt mit displays, slots, update_mode, reload_pending, show(key, data), save(key, data) -> bool,
    clear(key), set_slots(slots). files: Objekt mit reload_pending, write(path, offset, data) -> Größe,
    commit(files) (siehe files.FileWriter). Steht danach reload_pending, lädt main.py nach der Antwort neu."""
    try:
        msg = json.loads(bytes(line).decode("utf-8"))
    except Exception:
        return error_response("ungültiges JSON"), None, False
    if not isinstance(msg, dict):
        return error_response("Nachricht muss ein Objekt sein"), None, False
    cmd = msg.get("cmd")
    if cmd == "hello":
        hello = dict(HELLO)
        hello["time_ms"] = time_ms
        hello["displays"] = list(icons.displays) if icons else []
        hello["oled_slots"] = list(icons.slots) if icons else []
        hello["update_mode"] = bool(icons and icons.update_mode)
        hello["test_mode"] = bool(mode and mode.test)
        return _resp(hello), None, False
    if cmd == "set_test_mode":
        on = msg.get("on")
        if type(on) is not bool or mode is None:
            return error_response("on muss true/false sein"), None, False
        mode.test = on
        return _resp({"ok": True, "test_mode": on}), None, False
    if cmd == "set_sleep":
        on = msg.get("on")
        if type(on) is not bool or mode is None:
            return error_response("on muss true/false sein"), None, False
        mode.sleep = on
        return _resp({"ok": True}), None, False
    if cmd == "set_status":
        try:
            colors = _list(msg.get("colors"), "colors")
            if len(colors) != KEY_COUNT or mode is None:
                raise ValueError("colors muss genau %d Einträge haben" % KEY_COUNT)
            mode.status = [None if c is None else _color(c, "colors") for c in colors]
        except ValueError as e:
            return error_response(str(e)), None, False
        return _resp({"ok": True}), None, False
    if cmd in ("set_profile", "tap"):
        try:
            (_set_profile if cmd == "set_profile" else _tap)(msg, mode)
        except Exception as e:  # Vertrauensgrenze
            return error_response(str(e) or "ungültig"), None, False
        return _resp({"ok": True}), None, False
    if cmd in ("set_icon", "clear_icon", "show_icon"):
        try:
            if cmd == "show_icon":
                _show_icon(msg, icons, mode)
                return _resp({"ok": True}), None, False
            if cmd == "set_icon":
                return _set_icon(msg, icons), None, False
            icons.clear(_icon_key(msg, icons))
            return _resp({"ok": True}), None, False
        except Exception as e:  # Vertrauensgrenze
            return error_response(str(e) or "ungültiges Icon"), None, False
    if cmd in ("set_oled_slots", "write_file", "commit_files"):
        try:
            if cmd == "set_oled_slots":
                return _set_oled_slots(msg, icons), None, False
            return _file_cmd(cmd, msg, files), None, False
        except Exception as e:  # Vertrauensgrenze: auch OSError beim Schreiben darf nichts lahmlegen
            return error_response(str(e) or "Fehler beim Schreiben"), None, False
    if cmd == "get_config":
        return _resp({"ok": True, "config": config}), None, False
    if cmd == "set_config":
        save = msg.get("save", True)
        if type(save) is not bool:
            return error_response("save muss true/false sein"), None, False
        if "config" not in msg:
            return error_response("config fehlt"), None, False
        try:
            new = merge_config(config, msg["config"])
            if len(pack(new)) > NVM_BYTES:
                raise ValueError("Belegung zu groß für den Speicher des Boards")
        except Exception as e:  # Vertrauensgrenze: nichts darf das Board abstürzen lassen
            return error_response(str(e) or "ungültige config"), None, False
        return _resp({"ok": True}), new, save
    return error_response("unbekannter Befehl"), None, False

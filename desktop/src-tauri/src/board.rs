//! Verbindung zum Board: JSON-Zeilenprotokoll v2 (docs/protocol.md) mit Tastenereignissen.

use serde_json::{Value, json};
use std::io;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

pub trait Link: Send {
    fn write_all(&mut self, data: &[u8]) -> io::Result<()>;
    fn read_line(&mut self) -> io::Result<Option<Vec<u8>>>; // None = Timeout ohne Zeile
}

pub struct SerialLink {
    port: Box<dyn serialport::SerialPort>,
    buf: Vec<u8>,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct Hello {
    pub port: String,
    pub fw: String,
    pub proto: u32,
    pub time_ms: u64,
    /// v3: Tasten-Indizes mit OLED (v2: leer)
    pub displays: Vec<u8>,
    /// v3: Board im Update-Modus (Taste 1 beim Einstecken) – Icons werden nicht gespeichert
    pub update_mode: bool,
    /// Test-Modus: Board tippt nichts (v5; ältere Boards: immer aus)
    pub test_mode: bool,
    /// v4: konfigurierte OLED-Plätze (settings.toml); `displays` = davon gefundene
    pub oled_slots: Vec<u8>,
}

#[derive(Debug, PartialEq)]
pub enum BoardError {
    Board(String),
    Timeout,
    Lost(String),
    TooOld(u32),
}

#[derive(Debug, PartialEq)]
pub enum Event {
    /// rohe Taste runter/hoch (Vorschau; bis v7 auch Auslöser für PC-Aktionen)
    Key { key: u8, down: bool },
    /// v8: aufgelöste Geste – Slot-ID (`3`, `L3.hold`) und Typ des ausgelösten Eintrags
    Fire { id: String, kind: String },
}

pub struct Request {
    pub msg: Value,
    /// Wie lange auf die Antwort gewartet wird (commit_files braucht deutlich länger als 1 s)
    pub timeout: Duration,
    pub reply: Sender<Result<Value, BoardError>>,
}

const HELLO_TIMEOUT: Duration = Duration::from_millis(500); // docs/protocol.md: ~500 ms pro Port
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(1);
const WRITE_TIMEOUT: Duration = Duration::from_millis(500);
const MAX_LINE: usize = 4096; // Protokoll: höchstens 2048 Bytes pro Zeile
const CIRCUITPYTHON_VID: u16 = 0x239A;

/// Hello senden; nur ein MacroBoard mit `proto >= 2` wird angenommen.
pub fn hello(link: &mut dyn Link, port: &str) -> Result<Hello, BoardError> {
    let v = exchange(link, &json!({"cmd": "hello"}), HELLO_TIMEOUT, &mut |_| {})?;
    parse_hello(&v, port)
}

/// hello-Antwort auswerten (auch für ein erneutes hello über eine bestehende Verbindung).
pub fn parse_hello(v: &Value, port: &str) -> Result<Hello, BoardError> {
    if v["device"] != "macroboard" {
        return Err(BoardError::Board("kein MacroBoard".into()));
    }
    // fehlendes proto = vor v1 bzw. unbekannt → 0, also zu alt
    let proto = v["proto"]
        .as_u64()
        .and_then(|p| u32::try_from(p).ok())
        .unwrap_or(0);
    if proto < 2 {
        return Err(BoardError::TooOld(proto));
    }
    Ok(Hello {
        port: port.into(),
        fw: v["fw"].as_str().unwrap_or("").into(),
        proto,
        time_ms: v["time_ms"].as_u64().unwrap_or(0),
        displays: key_list(&v["displays"]),
        oled_slots: key_list(&v["oled_slots"]),
        update_mode: v["update_mode"].as_bool().unwrap_or(false),
        test_mode: v["test_mode"].as_bool().unwrap_or(false),
    })
}

fn key_list(v: &Value) -> Vec<u8> {
    v.as_array()
        .map(|a| a.iter().filter_map(|k| k.as_u64()).filter(|k| *k <= 8).map(|k| k as u8).collect())
        .unwrap_or_default()
}

/// Bedient Anfragen und reicht Ereignisse weiter, bis der Port wegfällt.
pub fn serve(
    link: &mut dyn Link,
    requests: &Receiver<Request>,
    on_event: &mut dyn FnMut(Event),
) -> BoardError {
    let why = loop {
        if let Ok(req) = requests.try_recv() {
            let r = exchange(link, &req.msg, req.timeout, on_event);
            let lost = match &r {
                Err(BoardError::Lost(e)) => Some(e.clone()),
                _ => None,
            };
            let _ = req.reply.send(r);
            if let Some(e) = lost {
                break e;
            }
        } else {
            match link.read_line() {
                // ponytail: verspätete ok-Zeilen werden hier verworfen; kommt eine erst nach dem
                // Senden der nächsten Anfrage, gilt sie als deren Antwort (Protokoll hat keine IDs)
                Ok(Some(line)) => _ = dispatch(&line, on_event),
                Ok(None) => {}
                Err(e) => break e.to_string(),
            }
        }
    };
    // Wartende Anfragen nicht hängen lassen
    for req in requests.try_iter() {
        let _ = req.reply.send(Err(BoardError::Lost(why.clone())));
    }
    BoardError::Lost(why)
}

pub struct PortInfo {
    pub name: String,
    pub vid: Option<u16>,
}

/// Nur USB-Ports (Bluetooth-COM-Ports blockieren beim Öffnen); CircuitPython-Boards zuerst.
/// Beschreibung eines seriellen Ports für den Einrichtungs-Assistenten; true = sieht nach einem Pico/CircuitPython aus.
pub fn port_label(vid: Option<u16>, product: Option<&str>, manufacturer: Option<&str>, bluetooth: bool) -> (String, bool) {
    if bluetooth {
        return ("Bluetooth – kein MacroBoard".into(), false);
    }
    let Some(vid) = vid else { return ("Serielles Gerät".into(), false) };
    let pico = vid == 0x2E8A || vid == 0x239A; // Raspberry Pi, Adafruit (CircuitPython)
    let name = [manufacturer, product].into_iter().flatten().collect::<Vec<_>>().join(" ");
    (if name.is_empty() { "USB-Gerät".into() } else { format!("USB · {name}") }, pico)
}

#[derive(serde::Serialize)]
pub struct PortRow {
    pub name: String,
    pub desc: String,
    pub pico: bool,
}

/// Alle seriellen Ports mit Beschreibung (Einrichtungs-Assistent).
pub fn list_ports() -> Vec<PortRow> {
    serialport::available_ports()
        .unwrap_or_default()
        .into_iter()
        .map(|p| {
            let (desc, pico) = match &p.port_type {
                serialport::SerialPortType::UsbPort(u) => port_label(Some(u.vid), u.product.as_deref(), u.manufacturer.as_deref(), false),
                serialport::SerialPortType::BluetoothPort => port_label(None, None, None, true),
                _ => port_label(None, None, None, false),
            };
            PortRow { name: p.port_name, desc, pico }
        })
        .collect()
}

pub fn candidates(ports: &[PortInfo], full: bool) -> Vec<String> {
    let mut usb: Vec<&PortInfo> = ports
        .iter()
        .filter(|p| p.vid.is_some_and(|v| full || v == CIRCUITPYTHON_VID))
        .collect();
    usb.sort_by_key(|p| p.vid != Some(CIRCUITPYTHON_VID)); // stabil
    usb.into_iter().map(|p| p.name.clone()).collect()
}

pub fn needs_full_scan(known: &[String], now: &[String]) -> bool {
    now.iter().any(|p| !known.contains(p))
}

fn lost(e: io::Error) -> BoardError {
    BoardError::Lost(e.to_string())
}

/// Ereignisse an `on_event`, Antwortzeilen (mit `ok`) zurück, alles andere verwerfen.
fn dispatch(line: &[u8], on_event: &mut dyn FnMut(Event)) -> Option<Value> {
    let v: Value = serde_json::from_slice(line).ok()?;
    if v.get("event").is_some() {
        let key = v["key"].as_u64().and_then(|k| u8::try_from(k).ok());
        if let (Some("key"), Some(key), Some(down)) =
            (v["event"].as_str(), key, v["down"].as_bool())
        {
            on_event(Event::Key { key, down });
        }
        if let (Some("fire"), Some(id), Some(kind)) = (v["event"].as_str(), v["id"].as_str(), v["type"].as_str()) {
            on_event(Event::Fire { id: id.into(), kind: kind.into() });
        }
        return None;
    }
    v["ok"].is_boolean().then_some(v)
}

/// Anfrage schreiben und bis zur `ok`-Zeile lesen; Ereignisse dazwischen weiterreichen.
fn exchange(
    link: &mut dyn Link,
    msg: &Value,
    timeout: Duration,
    on_event: &mut dyn FnMut(Event),
) -> Result<Value, BoardError> {
    let mut data = msg.to_string().into_bytes();
    data.push(b'\n');
    link.write_all(&data).map_err(lost)?;
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        let Some(line) = link.read_line().map_err(lost)? else {
            continue;
        };
        if let Some(v) = dispatch(&line, on_event) {
            if v["ok"] == true {
                return Ok(v);
            }
            return Err(BoardError::Board(
                v["error"].as_str().unwrap_or("Fehler").into(),
            ));
        }
    }
    Err(BoardError::Timeout)
}

/// Eine vollständige Zeile (ohne `\n`) aus dem Puffer nehmen; Teilzeilen bleiben liegen,
/// überlange Reste ohne Zeilenende werden verworfen.
fn take_line(buf: &mut Vec<u8>) -> Option<Vec<u8>> {
    if let Some(i) = buf.iter().position(|&b| b == b'\n') {
        let mut line: Vec<u8> = buf.drain(..=i).collect();
        line.pop();
        return Some(line);
    }
    if buf.len() > MAX_LINE {
        buf.clear();
    }
    None
}

/// Liest und verwirft Zeilen, bis eine Leseperiode (Port-Timeout) still bleibt. Gibt die Anzahl zurück.
/// Nach `hello` aufrufen: Reste früherer Sitzungen dürfen nicht als Antwort auf die nächste Anfrage gelten
/// (das Protokoll hat keine Anfrage-IDs).
pub fn drain(link: &mut dyn Link) -> io::Result<usize> {
    let mut n = 0;
    while link.read_line()?.is_some() {
        n += 1;
    }
    Ok(n)
}

/// Nur eine vollständige Config aus einer `get_config`-Antwort übernehmen – eine verspätete fremde
/// Antwort (`{"ok":true}`, hello …) darf die Config nie auf „nichts“ setzen.
pub fn config_from_reply(reply: &Value) -> Option<Value> {
    let c = reply.get("config")?;
    let keys_ok = c.get("keys").and_then(Value::as_array).is_some_and(|k| k.len() == 9);
    (keys_ok && c.get("leds").is_some_and(Value::is_object)).then(|| c.clone())
}

impl SerialLink {
    pub fn open(name: &str) -> io::Result<SerialLink> {
        let mut port = serialport::new(name, 115_200)
            .timeout(Duration::from_millis(50))
            .open()?;
        port.write_data_terminal_ready(true)?;
        let _ = port.clear(serialport::ClearBuffer::All); // Reste aus dem Treiberpuffer verwerfen
        Ok(SerialLink {
            port,
            buf: Vec::new(),
        })
    }
}

impl Link for SerialLink {
    /// serialport hat nur einen Timeout für Lesen und Schreiben (unter Windows je Aufruf 50 ms,
    /// danach `Ok(0)`/Teilschreiben). Ein Port, der nie liest (REPL-Konsole), würde sonst ewig
    /// blockieren bzw. `std::io::Write::write_all` bräche nach 50 ms mit `WriteZero` ab:
    /// darum eigene Schleife mit Gesamtfrist 500 ms.
    fn write_all(&mut self, mut data: &[u8]) -> io::Result<()> {
        let deadline = Instant::now() + WRITE_TIMEOUT;
        while !data.is_empty() {
            match self.port.write(data) {
                Ok(n) => data = &data[n..],
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::TimedOut | io::ErrorKind::Interrupted
                    ) => {}
                Err(e) => return Err(e),
            }
            if !data.is_empty() && Instant::now() >= deadline {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "Schreiben blockiert",
                ));
            }
        }
        Ok(())
    }

    fn read_line(&mut self) -> io::Result<Option<Vec<u8>>> {
        if let Some(line) = take_line(&mut self.buf) {
            return Ok(Some(line));
        }
        let mut chunk = [0u8; 1024];
        match self.port.read(&mut chunk) {
            Ok(n) => self.buf.extend_from_slice(&chunk[..n]),
            Err(e) if e.kind() == io::ErrorKind::TimedOut => {}
            Err(e) => return Err(e),
        }
        Ok(take_line(&mut self.buf))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::mpsc::channel;

    #[test]
    fn port_beschreibung_fuer_den_assistenten() {
        assert_eq!(port_label(Some(0x2E8A), Some("Pico"), Some("Raspberry Pi"), false), ("USB · Raspberry Pi Pico".into(), true));
        assert_eq!(port_label(Some(0x239A), None, None, false), ("USB-Gerät".into(), true));
        assert_eq!(port_label(Some(0x1A86), Some("USB-SERIAL CH340"), None, false), ("USB · USB-SERIAL CH340".into(), false));
        assert_eq!(port_label(None, None, None, true), ("Bluetooth – kein MacroBoard".into(), false));
        assert_eq!(port_label(None, None, None, false), ("Serielles Gerät".into(), false));
    }

    /// Jede Schreib-Aktion gibt den nächsten Stapel Antwortzeilen frei; sind alle
    /// Zeilen gelesen und keine Stapel mehr übrig, meldet `read_line` einen Fehler.
    struct FakeLink {
        pending: VecDeque<String>,
        batches: VecDeque<Vec<String>>,
        written: Vec<String>,
        fail_write: bool,
        /// Antworten erst ab diesem Zeitpunkt liefern (langsames Board)
        ready_at: Option<std::time::Instant>,
    }

    fn fake(initial: &[&str], batches: &[&[&str]]) -> FakeLink {
        let own = |b: &[&str]| b.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        FakeLink {
            pending: own(initial).into(),
            batches: batches.iter().map(|b| own(b)).collect(),
            written: vec![],
            fail_write: false,
            ready_at: None,
        }
    }

    impl Link for FakeLink {
        fn write_all(&mut self, data: &[u8]) -> io::Result<()> {
            if self.fail_write {
                return Err(io::Error::other("Schreibfehler"));
            }
            self.written.push(String::from_utf8(data.to_vec()).unwrap());
            if let Some(b) = self.batches.pop_front() {
                self.pending.extend(b);
            }
            Ok(())
        }
        fn read_line(&mut self) -> io::Result<Option<Vec<u8>>> {
            if self.ready_at.is_some_and(|t| std::time::Instant::now() < t) {
                std::thread::sleep(Duration::from_millis(5));
                return Ok(None);
            }
            if let Some(l) = self.pending.pop_front() {
                return Ok(Some(l.into_bytes()));
            }
            if self.batches.is_empty() {
                return Err(io::Error::other("Port weg"));
            }
            std::thread::sleep(Duration::from_millis(5));
            Ok(None)
        }
    }

    #[test]
    fn drain_discards_stale_lines_until_quiet() {
        // Reste einer früheren Sitzung (z. B. Antwort auf ein vorheriges hello) dürfen nicht als Antwort gelten
        let mut link = fake(&[r#"{"ok":true}"#, EV_DOWN], &[&[]]);
        assert_eq!(drain(&mut link).unwrap(), 2);
        assert!(link.pending.is_empty());
    }

    #[test]
    fn config_from_reply_accepts_only_real_configs() {
        let keys: Vec<Value> = (0..9).map(|_| serde_json::json!({"type": "none"})).collect();
        let good = serde_json::json!({"ok": true, "config": {"keys": keys, "leds": {"effect": "off"}}});
        assert_eq!(config_from_reply(&good), Some(good["config"].clone()));
        for bad in [
            serde_json::json!({"ok": true}),                                  // fremde Antwort (z. B. auf set_config)
            serde_json::json!({"ok": true, "config": null}),
            serde_json::json!({"ok": true, "config": {"keys": [], "leds": {}}}),
            serde_json::json!({"ok": true, "device": "macroboard"}),          // verspätetes hello
        ] {
            assert_eq!(config_from_reply(&bad), None, "{bad}");
        }
    }

    const HELLO2: &str = r#"{"ok":true,"device":"macroboard","proto":2,"fw":"circuitpython-0.2","keys":9,"time_ms":1234}"#;
    const EV_DOWN: &str = r#"{"event":"key","key":3,"down":true}"#;
    const EV_UP: &str = r#"{"event":"key","key":3,"down":false}"#;

    fn run_serve(
        link: &mut FakeLink,
        msgs: &[Value],
    ) -> (BoardError, Vec<Event>, Vec<Result<Value, BoardError>>) {
        let (tx, rx) = channel();
        let mut replies = vec![];
        for m in msgs {
            let (rtx, rrx) = channel();
            tx.send(Request {
                msg: m.clone(),
                timeout: Duration::from_secs(1),
                reply: rtx,
            })
            .unwrap();
            replies.push(rrx);
        }
        let mut events = vec![];
        let err = serve(link, &rx, &mut |e| events.push(e));
        let replies = replies
            .iter()
            .map(|r| r.try_recv().expect("keine Antwort"))
            .collect();
        (err, events, replies)
    }

    #[test]
    fn hello_v2_ok() {
        let mut link = fake(&[], &[&[HELLO2]]);
        let h = hello(&mut link, "COM14").unwrap();
        assert_eq!(
            (h.port.as_str(), h.fw.as_str(), h.proto, h.time_ms),
            ("COM14", "circuitpython-0.2", 2, 1234)
        );
        assert_eq!(link.written, vec!["{\"cmd\":\"hello\"}\n"]);
    }

    #[test]
    fn hello_v3_reports_displays_and_update_mode() {
        let v3 = r#"{"ok":true,"device":"macroboard","proto":3,"fw":"circuitpython-0.4","keys":9,"time_ms":5,"displays":[0,1,4],"update_mode":true}"#;
        let h = hello(&mut fake(&[], &[&[v3]]), "COM11").unwrap();
        assert_eq!((h.proto, h.displays.clone(), h.update_mode), (3, vec![0, 1, 4], true));
        let v4 = r#"{"ok":true,"device":"macroboard","proto":4,"fw":"circuitpython-0.5","displays":[0],"oled_slots":[0,1],"update_mode":false}"#;
        assert_eq!(hello(&mut fake(&[], &[&[v4]]), "COM11").unwrap().oled_slots, vec![0, 1]);
        let v5 = r#"{"ok":true,"device":"macroboard","proto":5,"fw":"circuitpython-0.8","test_mode":true}"#;
        assert!(hello(&mut fake(&[], &[&[v5]]), "COM11").unwrap().test_mode);
        assert!(!hello(&mut fake(&[], &[&[v4]]), "COM11").unwrap().test_mode); // v4 kennt ihn nicht → aus
        // v2-Board: keine Displays
        let h = hello(&mut fake(&[], &[&[HELLO2]]), "COM14").unwrap();
        assert_eq!((h.displays.clone(), h.update_mode), (vec![], false));
    }

    #[test]
    fn hello_v1_too_old() {
        let v1 = r#"{"ok":true,"device":"macroboard","proto":1,"fw":"circuitpython-0.1","keys":9}"#;
        assert_eq!(
            hello(&mut fake(&[], &[&[v1]]), "COM14").unwrap_err(),
            BoardError::TooOld(1)
        );
        let no_proto = r#"{"ok":true,"device":"macroboard"}"#;
        assert_eq!(
            hello(&mut fake(&[], &[&[no_proto]]), "COM14").unwrap_err(),
            BoardError::TooOld(0)
        );
    }

    #[test]
    fn hello_skips_noise_and_rejects_other_devices() {
        let mut link = fake(
            &[],
            &[&["Traceback (most recent call last):", EV_DOWN, HELLO2]],
        );
        assert_eq!(hello(&mut link, "COM14").unwrap().proto, 2);
        let other = r#"{"ok":true,"device":"toaster","proto":2}"#;
        assert!(matches!(
            hello(&mut fake(&[], &[&[other]]), "COM3"),
            Err(BoardError::Board(_))
        ));
    }

    #[test]
    fn events_between_request_and_reply() {
        let mut link = fake(&[], &[&[EV_DOWN, EV_UP, r#"{"ok":true,"config":{}}"#]]);
        let (err, events, replies) = run_serve(&mut link, &[json!({"cmd":"get_config"})]);
        assert!(matches!(err, BoardError::Lost(_)));
        assert_eq!(
            events,
            vec![
                Event::Key { key: 3, down: true },
                Event::Key {
                    key: 3,
                    down: false
                }
            ]
        );
        assert_eq!(replies, vec![Ok(json!({"ok":true,"config":{}}))]);
        assert_eq!(link.written, vec!["{\"cmd\":\"get_config\"}\n"]);
    }

    #[test]
    fn fire_events_are_forwarded_and_never_taken_as_reply() {
        let fire = r#"{"event":"fire","id":"L3.hold","type":"host"}"#;
        let mut link = fake(&[], &[&[fire, r#"{"event":"fire","id":5}"#, r#"{"ok":true}"#]]);
        let (_, events, replies) = run_serve(&mut link, &[json!({"cmd":"hello"})]);
        assert_eq!(events, vec![Event::Fire { id: "L3.hold".into(), kind: "host".into() }]);
        assert_eq!(replies, vec![Ok(json!({"ok":true}))]);
    }

    #[test]
    fn idle_events_are_forwarded() {
        let mut link = fake(&[EV_DOWN, "Müll", r#"{"ok":true}"#, EV_UP], &[]);
        let (err, events, _) = run_serve(&mut link, &[]);
        assert!(matches!(err, BoardError::Lost(_)));
        assert_eq!(
            events,
            vec![
                Event::Key { key: 3, down: true },
                Event::Key {
                    key: 3,
                    down: false
                }
            ]
        );
    }

    #[test]
    fn board_error_reply() {
        let mut link = fake(&[], &[&[r#"{"ok":false,"error":"ungültige Config"}"#]]);
        let (_, _, replies) = run_serve(&mut link, &[json!({"cmd":"set_config"})]);
        assert_eq!(
            replies,
            vec![Err(BoardError::Board("ungültige Config".into()))]
        );
    }

    #[test]
    fn request_timeout_keeps_serving() {
        let mut link = fake(&[], &[&[], &[r#"{"ok":true}"#]]);
        let (err, _, replies) = run_serve(&mut link, &[json!({"cmd":"a"}), json!({"cmd":"b"})]);
        assert!(matches!(err, BoardError::Lost(_)));
        assert_eq!(
            replies,
            vec![Err(BoardError::Timeout), Ok(json!({"ok":true}))]
        );
    }

    #[test]
    fn request_uses_its_own_timeout() {
        // commit_files braucht auf dem Board länger als 1 s – die Antwort darf nicht verloren gehen
        let mut link = fake(&[], &[&[r#"{"ok":true}"#]]);
        link.ready_at = Some(std::time::Instant::now() + Duration::from_millis(1200));
        let (tx, rx) = channel();
        let (rtx, rrx) = channel();
        tx.send(Request { msg: json!({"cmd":"commit_files"}), timeout: Duration::from_secs(3), reply: rtx }).unwrap();
        serve(&mut link, &rx, &mut |_| {});
        assert_eq!(rrx.try_recv().unwrap(), Ok(json!({"ok":true})));
    }

    #[test]
    fn lost_on_read_error() {
        let mut link = fake(&[], &[]);
        let msgs = [json!({"cmd":"hello"}), json!({"cmd":"get_config"})];
        let (err, _, replies) = run_serve(&mut link, &msgs);
        assert!(matches!(err, BoardError::Lost(_)));
        assert!(
            replies
                .iter()
                .all(|r| matches!(r, Err(BoardError::Lost(_))))
        );
    }

    #[test]
    fn lost_on_write_error() {
        let mut link = fake(&[], &[&[r#"{"ok":true}"#]]);
        link.fail_write = true;
        let (err, _, replies) = run_serve(&mut link, &[json!({"cmd":"hello"})]);
        assert!(matches!(err, BoardError::Lost(_)));
        assert!(matches!(replies[0], Err(BoardError::Lost(_))));
    }

    #[test]
    fn candidates_full_and_fast() {
        let p = |name: &str, vid| PortInfo {
            name: name.into(),
            vid,
        };
        let ports = [
            p("COM5", None),
            p("COM3", Some(0x303A)),
            p("COM13", Some(0x239A)),
            p("COM14", Some(0x239A)),
        ];
        assert_eq!(candidates(&ports, true), vec!["COM13", "COM14", "COM3"]);
        assert_eq!(candidates(&ports, false), vec!["COM13", "COM14"]);
    }

    #[test]
    fn full_scan_when_port_appears() {
        let v = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert!(needs_full_scan(&v(&["COM5"]), &v(&["COM5", "COM14"])));
        assert!(!needs_full_scan(&v(&["COM5"]), &v(&["COM5"])));
        assert!(!needs_full_scan(&v(&["COM5", "COM14"]), &v(&["COM5"])));
    }

    #[test]
    fn take_line_keeps_partial_bytes() {
        let mut buf = b"{\"a\":1}\n{\"b\"".to_vec();
        assert_eq!(take_line(&mut buf), Some(b"{\"a\":1}".to_vec()));
        assert_eq!(take_line(&mut buf), None);
        assert_eq!(buf, b"{\"b\"");
        let mut junk = vec![b'x'; 5000]; // ohne Zeilenende über der Grenze: verwerfen
        assert_eq!(take_line(&mut junk), None);
        assert!(junk.is_empty());
    }
}

//! Belegungen (Protokoll v8): Slot-IDs (`3`, `3.hold`, `L3.double`), Programm-Profile, Vordergrundprogramm.
//! Eine Belegung ist ein Objekt `{"keys":[9], "layer":[9]}` – die Board-Config oder `Profile::config`.
use crate::actions::Actions;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    pub layer: bool,
    pub key: usize,
    /// None = Tippen, sonst "hold" | "double"
    pub gesture: Option<String>,
}

pub fn parse_slot(id: &str) -> Option<Slot> {
    let (layer, rest) = match id.strip_prefix('L') {
        Some(r) => (true, r),
        None => (false, id),
    };
    let (key, gesture) = match rest.split_once('.') {
        Some((k, g @ ("hold" | "double"))) => (k, Some(g.to_string())),
        Some(_) => return None,
        None => (rest, None),
    };
    let key: usize = key.parse().ok().filter(|k| *k < 9)?;
    Some(Slot { layer, key, gesture })
}

/// Der schlichte Eintrag, den dieser Slot auslöst (ohne Gesten); fehlt er, `none`.
pub fn entry_at(map: &Value, id: &str) -> Value {
    let none = json!({"type": "none"});
    let Some(s) = parse_slot(id) else { return none };
    let e = &map[if s.layer { "layer" } else { "keys" }][s.key];
    let e = match &s.gesture {
        Some(g) => &e[g.as_str()],
        None => e,
    };
    match e.as_object() {
        Some(o) => {
            let mut o = o.clone();
            o.remove("hold");
            o.remove("double");
            Value::Object(o)
        }
        None => none,
    }
}

/// Slot leeren: Tippen wird `none` (Gesten bleiben), eine Geste fällt weg.
pub fn clear_slot(map: &mut Value, id: &str) {
    let Some(s) = parse_slot(id) else { return };
    let Some(e) = map[if s.layer { "layer" } else { "keys" }].get_mut(s.key).and_then(Value::as_object_mut) else { return };
    match &s.gesture {
        Some(g) => {
            e.remove(g);
        }
        None => {
            e.retain(|k, _| k == "hold" || k == "double");
            e.insert("type".into(), json!("none"));
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    /// Programme (exe-Dateinamen, klein), für die das Profil gilt
    #[serde(default)]
    pub exes: Vec<String>,
    /// `{"keys":[9], "layer":[9]}`
    pub config: Value,
    #[serde(default)]
    pub actions: Actions,
}

impl Profile {
    /// Nachricht ans Board (v8): diese Tasten statt der gespeicherten.
    pub fn set_profile_msg(&self) -> Value {
        let none = || Value::Array(vec![json!({"type": "none"}); 9]);
        let layer = if self.config["layer"].is_array() { self.config["layer"].clone() } else { none() };
        json!({"cmd": "set_profile", "keys": self.config["keys"], "layer": layer})
    }
}

/// Profil für ein Programm (exe-Name, Groß/Klein egal); das erste passende gewinnt.
pub fn profile_for<'a>(profiles: &'a [Profile], exe: &str) -> Option<&'a Profile> {
    let exe = exe_name(exe);
    let stem = exe.strip_suffix(".exe").unwrap_or(&exe);
    profiles.iter().find(|p| p.exes.iter().any(|e| {
        let key = exe_name(e.trim());
        key.strip_suffix(".exe").unwrap_or(&key).eq_ignore_ascii_case(stem)
    }))
}

/// Profil, das gilt: fest eingestellt (pin: Some("") = Standard, Some(id)) oder automatisch nach Programm.
/// Ein fest eingestelltes, inzwischen gelöschtes Profil fällt auf automatisch zurück.
pub fn pick_profile<'a>(profiles: &'a [Profile], pin: Option<&str>, exe: Option<&str>) -> Option<&'a Profile> {
    match pin {
        Some("") => None,
        Some(id) if profiles.iter().any(|p| p.id == id) => profiles.iter().find(|p| p.id == id),
        _ => exe.and_then(|e| profile_for(profiles, e)),
    }
}

/// Fehlt → keine Profile; kaputt → keine und Datei nach `.bak`.
pub fn load(path: &Path) -> Vec<Profile> {
    match std::fs::read(path) {
        Ok(b) => serde_json::from_slice(&b).unwrap_or_else(|_| {
            let _ = std::fs::copy(path, path.with_extension("json.bak"));
            vec![]
        }),
        Err(_) => vec![],
    }
}

pub fn save(path: &Path, profiles: &[Profile]) -> std::io::Result<()> {
    crate::actions::write_atomic(path, &serde_json::to_vec_pretty(profiles)?)
}

/// (Prozess-ID, exe-Dateiname klein) des Fensters im Vordergrund.
#[cfg(windows)]
pub fn foreground() -> Option<(u32, String)> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    // SAFETY: nur lesende Abfragen; der Puffer lebt bis zum Ende, das Handle wird geschlossen.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len);
        CloseHandle(h);
        if ok == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        Some((pid, exe_name(&path)))
    }
}

#[cfg(not(windows))]
pub fn foreground() -> Option<(u32, String)> {
    None
}

pub fn exe_name(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or(path).to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map() -> Value {
        let mut keys = vec![json!({"type": "none"}); 9];
        keys[3] = json!({"type": "host", "hold": {"type": "combo", "codes": [4]}, "double": {"type": "host"}});
        let mut layer = vec![json!({"type": "none"}); 9];
        layer[0] = json!({"type": "consumer", "code": 233});
        json!({"keys": keys, "layer": layer, "leds": {}})
    }

    #[test]
    fn slot_ids() {
        assert_eq!(parse_slot("3"), Some(Slot { layer: false, key: 3, gesture: None }));
        assert_eq!(parse_slot("L8.double"), Some(Slot { layer: true, key: 8, gesture: Some("double".into()) }));
        for bad in ["9", "x", "3.long", "L", "", "-1", "3.hold.x"] {
            assert_eq!(parse_slot(bad), None, "{bad}");
        }
    }

    #[test]
    fn entry_at_slot_is_plain() {
        let m = map();
        assert_eq!(entry_at(&m, "3"), json!({"type": "host"}));
        assert_eq!(entry_at(&m, "3.hold"), json!({"type": "combo", "codes": [4]}));
        assert_eq!(entry_at(&m, "L0"), json!({"type": "consumer", "code": 233}));
        assert_eq!(entry_at(&m, "L0.hold"), json!({"type": "none"}));
        assert_eq!(entry_at(&json!({"keys": []}), "L4"), json!({"type": "none"})); // alte Config ohne layer
    }

    #[test]
    fn clear_slot_keeps_other_gestures() {
        let mut m = map();
        clear_slot(&mut m, "3.hold");
        assert_eq!(m["keys"][3], json!({"type": "host", "double": {"type": "host"}}));
        clear_slot(&mut m, "3");
        assert_eq!(m["keys"][3], json!({"type": "none", "double": {"type": "host"}}));
        clear_slot(&mut m, "L0");
        assert_eq!(m["layer"][0], json!({"type": "none"}));
        clear_slot(&mut json!({"keys": []}), "L4"); // nichts da – kein Absturz
    }

    #[test]
    fn profile_lookup_ignores_case_and_message_has_layer() {
        let p = Profile { id: "a".into(), name: "PS".into(), exes: vec!["photoshop.exe".into()], config: json!({"keys": []}), ..Default::default() };
        let list = vec![p.clone()];
        assert_eq!(profile_for(&list, "Photoshop.EXE").map(|p| p.id.as_str()), Some("a"));
        assert!(profile_for(&list, "code.exe").is_none());
        assert_eq!(p.set_profile_msg()["layer"].as_array().unwrap().len(), 9);
        assert_eq!(exe_name(r"C:\Program Files\Adobe\Photoshop.exe"), "photoshop.exe");
    }

    #[test]
    fn fest_eingestelltes_profil_gewinnt() {
        let mk = |id: &str, exe: &str| Profile { id: id.into(), name: id.into(), exes: vec![exe.into()], config: json!({"keys": []}), ..Default::default() };
        let list = vec![mk("a", "obs64.exe"), mk("b", "code.exe")];
        let id = |x: Option<&Profile>| x.map(|p| p.id.clone());
        assert_eq!(id(pick_profile(&list, None, Some("obs64.exe"))), Some("a".into())); // automatisch
        assert_eq!(id(pick_profile(&list, Some("b"), Some("obs64.exe"))), Some("b".into())); // fest
        assert_eq!(id(pick_profile(&list, Some(""), Some("obs64.exe"))), None); // fest Standard
        assert_eq!(id(pick_profile(&list, Some("weg"), Some("code.exe"))), Some("b".into())); // gelöscht → automatisch
        assert_eq!(id(pick_profile(&list, None, None)), None);
    }

    #[test]
    fn load_save_roundtrip() {
        let d = std::env::temp_dir().join(format!("mb-profiles-{}", std::process::id()));
        let p = d.join("profiles.json");
        assert!(load(&p).is_empty());
        let list = vec![Profile { id: "1".into(), name: "X".into(), config: map(), ..Default::default() }];
        save(&p, &list).unwrap();
        assert_eq!(load(&p), list);
        std::fs::write(&p, "{kaputt").unwrap();
        assert!(load(&p).is_empty());
        assert!(d.join("profiles.json.bak").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    #[ignore] // von Hand: zeigt das Programm im Vordergrund
    fn reads_foreground() {
        eprintln!("{:?}", foreground());
    }
}

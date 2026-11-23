//! OLED-Icons: Die Oberfläche erzeugt die 360-Byte-Bilder, Rust merkt sie sich (oled_icons.json) und schickt
//! sie selbst ans Board – auch ohne offenes Fenster. Jedes Bild trägt das „Gesicht“ der Taste (Belegung +
//! Aktion), aus dem es gezeichnet wurde; gesendet wird nur, wenn das Gesicht zur aktuellen Belegung passt.
use crate::actions::{Action, Actions};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Cached {
    pub face: String,
    /// Base64, 360 Bytes SSD1306-Seitenformat
    pub data: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Custom {
    /// Editor-Dokument (OledDoc der Oberfläche), damit sich das Design später weiter bearbeiten lässt
    pub doc: Value,
    pub data: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct OledCache {
    pub keys: BTreeMap<String, Cached>,
    /// Eigene Designs aus dem OLED-Editor – haben Vorrang und gelten unabhängig von der Belegung
    #[serde(default)]
    pub custom: BTreeMap<String, Custom>,
    /// Live-Anzeige je Taste (Uhr, CPU, …) – liegt nur im RAM des Boards über dem Icon
    #[serde(default)]
    pub live: BTreeMap<String, crate::oled_live::Widget>,
}

/// Kanonisches JSON (Schlüssel sortiert, ohne Leerzeichen) – unabhängig von der Reihenfolge, in der
/// Oberfläche oder Board die Felder liefern.
fn canonical(v: &Value) -> String {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            let parts: Vec<String> = keys
                .iter()
                .map(|k| format!("{}:{}", Value::String((*k).clone()), canonical(&m[*k])))
                .collect();
            format!("{{{}}}", parts.join(","))
        }
        Value::Array(a) => format!("[{}]", a.iter().map(canonical).collect::<Vec<_>>().join(",")),
        other => other.to_string(),
    }
}

/// „Gesicht“ einer Taste: woraus ihr Icon gezeichnet wird.
pub fn face_of(entry: &Value, action: Option<&Action>) -> String {
    let action = action.map(|a| serde_json::to_value(a).unwrap_or(Value::Null)).unwrap_or(Value::Null);
    canonical(&serde_json::json!({ "entry": entry, "action": action }))
}

impl OledCache {
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self).unwrap_or_default())?;
        std::fs::rename(tmp, path)
    }

    pub fn set(&mut self, key: u8, face: String, data: String) {
        self.keys.insert(key.to_string(), Cached { face, data });
    }

    /// Eigenes Design setzen (`Some((doc, data))`) oder entfernen (`None` = zurück auf automatisch).
    pub fn set_custom(&mut self, key: u8, design: Option<(Value, String)>) {
        match design {
            Some((doc, data)) => self.custom.insert(key.to_string(), Custom { doc, data }),
            None => self.custom.remove(&key.to_string()),
        };
    }

    pub fn set_live(&mut self, key: u8, w: Option<crate::oled_live::Widget>) {
        match w {
            Some(w) => self.live.insert(key.to_string(), w),
            None => self.live.remove(&key.to_string()),
        };
    }

    pub fn live_map(&self) -> BTreeMap<u8, crate::oled_live::Widget> {
        self.live.iter().filter_map(|(k, w)| Some((k.parse().ok()?, *w))).collect()
    }

    /// Editor-Dokumente je Taste (für die Oberfläche).
    /// Für die Oberfläche: Dokument (Editor) + gesendete Pixel (Vorschau = Board).
    pub fn custom_docs(&self) -> BTreeMap<u8, Value> {
        self.custom
            .iter()
            .filter_map(|(k, c)| Some((k.parse().ok()?, serde_json::json!({"doc": c.doc, "data": c.data}))))
            .collect()
    }

    /// Was ans Board geht: je Taste mit Display `Some(data)` (set_icon) oder `None` (clear_icon).
    pub fn plan(&self, displays: &[u8], config: &Value, actions: &Actions) -> Vec<(u8, Option<String>)> {
        displays
            .iter()
            .filter(|&&k| k <= 8)
            .map(|&k| {
                if let Some(c) = self.custom.get(&k.to_string()) {
                    return (k, Some(c.data.clone()));
                }
                let entry = config["keys"].get(k as usize).cloned().unwrap_or(Value::Null);
                let face = face_of(&entry, actions.keys.get(&k.to_string()));
                let data = self.keys.get(&k.to_string()).filter(|c| c.face == face).map(|c| c.data.clone());
                (k, data)
            })
            .collect()
    }
}

/// Höchstens ein OLED-Abgleich gleichzeitig; Anstöße während er läuft ergeben genau eine weitere Runde.
/// (Mehrere parallele Abgleiche könnten ein älteres Bild nach einem neueren schicken.)
#[derive(Default)]
pub struct SyncGate(std::sync::Mutex<(bool, bool)>); // (läuft, nochmal)

impl SyncGate {
    /// true = der Aufrufer startet den Worker; false = der laufende Worker macht noch eine Runde.
    pub fn request(&self) -> bool {
        let mut g = self.0.lock().unwrap();
        if g.0 {
            g.1 = true;
            false
        } else {
            g.0 = true;
            true
        }
    }

    /// Nach einer Runde des Workers: true = noch eine Runde, false = fertig (Gate wieder frei).
    pub fn next(&self) -> bool {
        let mut g = self.0.lock().unwrap();
        if g.1 {
            g.1 = false;
            true
        } else {
            g.0 = false;
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sync_gate_runs_one_worker_and_one_extra_round() {
        let g = SyncGate::default();
        assert!(g.request()); // erster Aufruf startet den Worker
        assert!(!g.request()); // während er läuft: nur vormerken
        assert!(!g.request()); // mehrfach vormerken = eine Runde
        assert!(g.next()); // Worker macht genau eine weitere Runde
        assert!(!g.next()); // dann ist er fertig
        assert!(g.request()); // danach startet wieder ein neuer
    }

    fn act(target: &str) -> Action {
        Action { kind: "open".into(), target: target.into(), ..Default::default() }
    }

    #[test]
    fn face_ignores_key_order() {
        let a: Value = serde_json::from_str(r#"{"type":"combo","codes":[224,4]}"#).unwrap();
        let b: Value = serde_json::from_str(r#"{"codes":[224,4],"type":"combo"}"#).unwrap();
        assert_eq!(face_of(&a, None), face_of(&b, None));
        assert_ne!(face_of(&a, None), face_of(&json!({"type":"combo","codes":[224,5]}), None));
        assert_ne!(face_of(&json!({"type":"host"}), Some(&act("a.exe"))), face_of(&json!({"type":"host"}), Some(&act("b.exe"))));
    }

    #[test]
    fn plan_sends_matching_clears_stale_skips_keys_without_display() {
        let config = json!({"keys": [
            {"type":"consumer","code":233}, {"type":"host"}, {"type":"none"},
            {"type":"none"}, {"type":"none"}, {"type":"none"}, {"type":"none"}, {"type":"none"}, {"type":"none"}
        ]});
        let mut actions = Actions::default();
        actions.keys.insert("1".into(), act("calc.exe"));
        let mut c = OledCache::default();
        c.set(0, face_of(&config["keys"][0], None), "AAA".into()); // passt
        c.set(1, face_of(&json!({"type":"host"}), Some(&act("notepad.exe"))), "BBB".into()); // veraltet
        c.set(7, face_of(&config["keys"][7], None), "CCC".into()); // Taste ohne Display
        let plan = c.plan(&[0, 1, 2], &config, &actions);
        assert_eq!(plan, vec![(0, Some("AAA".into())), (1, None), (2, None)]);
    }

    #[test]
    fn custom_design_wins_regardless_of_assignment() {
        let config = json!({"keys": [{"type":"none"}, {"type":"none"}, {"type":"none"}, {"type":"none"},
            {"type":"none"}, {"type":"none"}, {"type":"none"}, {"type":"none"}, {"type":"none"}]});
        let mut c = OledCache::default();
        c.set(0, face_of(&config["keys"][0], None), "AUTO".into());
        c.set_custom(0, Some((json!({"text": "Hi"}), "EIGEN".into())));
        c.set_custom(1, Some((json!({"text": "Zwei"}), "ZWEI".into())));
        assert_eq!(c.plan(&[0, 1, 2], &config, &Actions::default()),
            vec![(0, Some("EIGEN".into())), (1, Some("ZWEI".into())), (2, None)]);
        // Vorschau braucht die gesendeten Pixel, nicht nur das Dokument (sonst weicht sie vom Board ab)
        assert_eq!(c.custom_docs().get(&1), Some(&json!({"doc": {"text": "Zwei"}, "data": "ZWEI"})));
        c.set_custom(0, None); // zurück auf automatisch
        assert_eq!(c.plan(&[0], &config, &Actions::default()), vec![(0, Some("AUTO".into()))]);
    }

    #[test]
    fn load_missing_or_broken_is_empty_and_roundtrip_works() {
        let dir = std::env::temp_dir().join(format!("mb-oled-{}", std::process::id()));
        let p = dir.join("oled_icons.json");
        assert_eq!(OledCache::load(&p), OledCache::default());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&p, "{kaputt").unwrap();
        assert_eq!(OledCache::load(&p), OledCache::default());
        let mut c = OledCache::default();
        c.set(4, "f".into(), "d".into());
        c.save(&p).unwrap();
        assert_eq!(OledCache::load(&p), c);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

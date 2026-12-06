//! Status-Licht: welche Taste zeigt gerade welchen PC-Zustand (Firmware `set_status`, Protokoll v7).
use crate::actions::{Action, Actions};
use std::collections::BTreeMap;

/// Umschalt-Tasten mit Tasten-Kombination: Zustand B aktiv? (je Slot, nur im RAM)
pub type Toggles = BTreeMap<String, bool>;

/// Zustand einer Umschalt-Taste: Mikrofon = echter Windows-Zustand, sonst das Gedächtnis der App.
pub fn toggle_on(action: &Action, slot: &str, audio: Audio, toggles: &Toggles) -> Option<bool> {
    if action.kind != "toggle" {
        return None;
    }
    if action.target == "mic" {
        return audio.mic;
    }
    Some(toggles.get(slot).copied().unwrap_or(false))
}
use serde::Serialize;
use serde_json::Value;

pub const RED: [u8; 3] = [255, 0, 0];
/// Medien-Code „Stumm“ (Lautsprecher)
const CONSUMER_MUTE: u64 = 226;

/// Zustand am PC; None = unbekannt (kein Gerät, Abfrage fehlgeschlagen).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Audio {
    pub mic: Option<bool>,
    pub speaker: Option<bool>,
    /// Lautstärke des Wiedergabegeräts 0–1 (Live-OLED)
    pub volume: Option<f32>,
    /// Spitzenpegel des laufenden Windows-Wiedergabegeräts (0–1).
    pub music_bands: Option<[f32; 4]>,
    pub kick_beat: f32,
    pub bass_beat: f32,
    pub melody_beat: f32,
    /// Mixer classification: 0 = ruhig, 1 = Beat, 2 = Aufbau, 3 = Drop.
    pub music_section: u8,
    /// True while closely spaced kick hits are being detected.
    pub kickroll_active: bool,
}

/// Farbe je Taste (9): Mikro-Tasten rot, wenn das Mikro stumm ist; „Stumm“-Medientasten rot, wenn der Lautsprecher stumm ist;
/// Umschalt-Tasten immer in der Farbe ihres Zustands.
pub fn status_colors(config: &Value, actions: &Actions, audio: Audio, toggles: &Toggles) -> Vec<Option<[u8; 3]>> {
    (0..9)
        .map(|i| {
            let key = &config["keys"][i];
            if let Some(a) = actions.keys.get(&i.to_string()).filter(|a| key["type"] == "host" && a.kind == "toggle") {
                let on = toggle_on(a, &i.to_string(), audio, toggles)?;
                return a.states.get(on as usize).map(|s| s.color);
            }
            let on = (is_mic_key(config, actions, i) && audio.mic == Some(true))
                || (key["type"] == "consumer" && key["code"].as_u64() == Some(CONSUMER_MUTE) && audio.speaker == Some(true));
            on.then_some(RED)
        })
        .collect()
}

/// Taste schaltet beim Tippen das Mikro (host + Aktion mic)?
pub fn is_mic_key(config: &Value, actions: &Actions, i: usize) -> bool {
    config["keys"][i]["type"] == "host" && actions.keys.get(&i.to_string()).is_some_and(|a| a.kind == "mic")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::{Action, ToggleState};
    use serde_json::json;

    fn setup() -> (Value, Actions) {
        let mut keys = vec![json!({"type": "none"}); 9];
        keys[0] = json!({"type": "host"});
        keys[1] = json!({"type": "consumer", "code": 226});
        keys[2] = json!({"type": "host"});
        keys[3] = json!({"type": "consumer", "code": 233});
        let mut actions = Actions::default();
        let act = |kind: &str| Action { kind: kind.into(), ..Default::default() };
        actions.keys.insert("0".into(), act("mic"));
        actions.keys.insert("2".into(), act("sound"));
        actions.keys.insert("5".into(), act("mic")); // Aktion liegt noch herum, Taste ist aber keine host-Taste
        (json!({"keys": keys}), actions)
    }

    #[test]
    fn mic_key_red_only_while_muted() {
        let (c, a) = setup();
        let on = status_colors(&c, &a, Audio { mic: Some(true), speaker: Some(false), volume: None, music_bands: None, kick_beat: 0.0, bass_beat: 0.0, melody_beat: 0.0, music_section: 0, kickroll_active: false }, &NO);
        assert_eq!(on[0], Some(RED));
        assert!(on.iter().enumerate().all(|(i, x)| i == 0 || x.is_none()), "{on:?}");
        assert!(status_colors(&c, &a, Audio { mic: Some(false), speaker: Some(false), volume: None, music_bands: None, kick_beat: 0.0, bass_beat: 0.0, melody_beat: 0.0, music_section: 0, kickroll_active: false }, &NO).iter().all(Option::is_none));
        assert!(status_colors(&c, &a, Audio::default(), &NO).iter().all(Option::is_none)); // unbekannt = aus
    }

    #[test]
    fn mute_media_key_red_while_speaker_muted() {
        let (c, a) = setup();
        let on = status_colors(&c, &a, Audio { mic: Some(false), speaker: Some(true), volume: None, music_bands: None, kick_beat: 0.0, bass_beat: 0.0, melody_beat: 0.0, music_section: 0, kickroll_active: false }, &NO);
        assert_eq!(on[1], Some(RED));
        assert_eq!(on.iter().filter(|x| x.is_some()).count(), 1);
    }

    const NO: Toggles = Toggles::new();
    const GREEN: [u8; 3] = [0, 200, 0];

    fn toggle(target: &str) -> Action {
        let st = |label: &str, color| ToggleState { label: label.into(), color };
        Action { kind: "toggle".into(), target: target.into(), states: vec![st("an", GREEN), st("aus", RED)], ..Default::default() }
    }

    #[test]
    fn umschalt_taste_zeigt_immer_die_farbe_ihres_zustands() {
        let (c, mut a) = setup();
        a.keys.insert("0".into(), toggle("mic"));
        a.keys.insert("2".into(), toggle("keys"));
        let audio = |mic| Audio { mic, speaker: Some(false), volume: None, music_bands: None, kick_beat: 0.0, bass_beat: 0.0, melody_beat: 0.0, music_section: 0, kickroll_active: false };
        let on = status_colors(&c, &a, audio(Some(false)), &NO);
        assert_eq!((on[0], on[2]), (Some(GREEN), Some(GREEN)));
        let mut t = Toggles::new();
        t.insert("2".into(), true);
        let on = status_colors(&c, &a, audio(Some(true)), &t);
        assert_eq!((on[0], on[2]), (Some(RED), Some(RED)));
        assert_eq!(status_colors(&c, &a, audio(None), &NO)[0], None); // Mikro unbekannt: kein Licht
    }

    #[test]
    fn toggle_state_aus_mikro_oder_gedaechtnis() {
        let mut t = Toggles::new();
        let a = Audio { mic: Some(true), speaker: None, volume: None, music_bands: None, kick_beat: 0.0, bass_beat: 0.0, melody_beat: 0.0, music_section: 0, kickroll_active: false };
        assert_eq!(toggle_on(&toggle("mic"), "4", a, &t), Some(true));
        assert_eq!(toggle_on(&toggle("keys"), "4", a, &t), Some(false));
        t.insert("4".into(), true);
        assert_eq!(toggle_on(&toggle("keys"), "4", a, &t), Some(true));
        assert_eq!(toggle_on(&Action { kind: "mic".into(), ..Default::default() }, "4", a, &t), None);
    }

    #[test]
    fn always_nine_entries_even_without_config() {
        assert_eq!(status_colors(&json!(null), &Actions::default(), Audio { mic: Some(true), speaker: Some(true), volume: None, music_bands: None, kick_beat: 0.0, bass_beat: 0.0, melody_beat: 0.0, music_section: 0, kickroll_active: false }, &NO), vec![None; 9]);
    }
}

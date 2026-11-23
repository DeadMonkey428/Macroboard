//! Status-Licht: welche Taste zeigt gerade welchen PC-Zustand (Firmware `set_status`, Protokoll v7).
use crate::actions::Actions;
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
}

/// Farbe je Taste (9): Mikro-Tasten rot, wenn das Mikro stumm ist; „Stumm“-Medientasten rot, wenn der Lautsprecher stumm ist.
pub fn status_colors(config: &Value, actions: &Actions, audio: Audio) -> Vec<Option<[u8; 3]>> {
    (0..9)
        .map(|i| {
            let key = &config["keys"][i];
            let on = match key["type"].as_str() {
                Some("host") => actions.keys.get(&i.to_string()).is_some_and(|a| a.kind == "mic") && audio.mic == Some(true),
                Some("consumer") => key["code"].as_u64() == Some(CONSUMER_MUTE) && audio.speaker == Some(true),
                _ => false,
            };
            on.then_some(RED)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::Action;
    use serde_json::json;

    fn setup() -> (Value, Actions) {
        let mut keys = vec![json!({"type": "none"}); 9];
        keys[0] = json!({"type": "host"});
        keys[1] = json!({"type": "consumer", "code": 226});
        keys[2] = json!({"type": "host"});
        keys[3] = json!({"type": "consumer", "code": 233});
        let mut actions = Actions::default();
        let act = |kind: &str| Action { kind: kind.into(), target: String::new(), args: String::new(), label: String::new() };
        actions.keys.insert("0".into(), act("mic"));
        actions.keys.insert("2".into(), act("sound"));
        actions.keys.insert("5".into(), act("mic")); // Aktion liegt noch herum, Taste ist aber keine host-Taste
        (json!({"keys": keys}), actions)
    }

    #[test]
    fn mic_key_red_only_while_muted() {
        let (c, a) = setup();
        let on = status_colors(&c, &a, Audio { mic: Some(true), speaker: Some(false) });
        assert_eq!(on[0], Some(RED));
        assert!(on.iter().enumerate().all(|(i, x)| i == 0 || x.is_none()), "{on:?}");
        assert!(status_colors(&c, &a, Audio { mic: Some(false), speaker: Some(false) }).iter().all(Option::is_none));
        assert!(status_colors(&c, &a, Audio::default()).iter().all(Option::is_none)); // unbekannt = aus
    }

    #[test]
    fn mute_media_key_red_while_speaker_muted() {
        let (c, a) = setup();
        let on = status_colors(&c, &a, Audio { mic: Some(false), speaker: Some(true) });
        assert_eq!(on[1], Some(RED));
        assert_eq!(on.iter().filter(|x| x.is_some()).count(), 1);
    }

    #[test]
    fn always_nine_entries_even_without_config() {
        assert_eq!(status_colors(&json!(null), &Actions::default(), Audio { mic: Some(true), speaker: Some(true) }), vec![None; 9]);
    }
}

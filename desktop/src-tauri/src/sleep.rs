//! Ruhezustand: LEDs und OLEDs aus, wenn der PC gesperrt oder eine Weile unbenutzt ist (Firmware `set_sleep`, v10).
use std::path::Path;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Prefs {
    /// aus, solange der PC gesperrt ist
    #[serde(default = "yes")]
    pub sleep_lock: bool,
    /// aus nach so vielen Minuten ohne Eingabe; 0 = nie
    #[serde(default = "fifteen")]
    pub idle_min: u32,
    /// Musikreaktion der LEDs aktiv?
    #[serde(default)]
    pub music_leds: bool,
    /// bass oder melody, getrennte Frequenzquellen.
    #[serde(default = "bass_source")]
    pub music_source: String,
    /// Musikmodus erstellt eine passende Farbpalette statt der eingestellten LED-Farben.
    #[serde(default = "yes")]
    pub music_auto_colors: bool,
    /// Musikempfindlichkeit in Prozent (10 = nur laute Signale, 100 = reagiert auf leise Signale).
    #[serde(default = "normal_sensitivity", deserialize_with = "deserialize_sensitivity")]
    pub music_sensitivity: u8,
    /// Erkennt grobe Songabschnitte und wechselt passend den Board-Effekt.
    #[serde(default)]
    pub music_mixer: bool,
    /// Farbe, in die das ganze Board bei einem erkannten Musik-Impuls aufblitzt.
    #[serde(default = "default_music_flash_color")]
    pub music_flash_color: [u8; 3],
    /// Farbe, die bei Kick/Bass zwischen den Beats leuchtet.
    #[serde(default = "default_music_rest_color")]
    pub music_rest_color: [u8; 3],
}

fn yes() -> bool {
    true
}
fn fifteen() -> u32 {
    15
}
fn bass_source() -> String { "bass".into() }
fn normal_sensitivity() -> u8 { 55 }
fn deserialize_sensitivity<'de, D>(deserializer: D) -> Result<u8, D::Error>
where D: serde::Deserializer<'de> {
    let value = <u8 as serde::Deserialize>::deserialize(deserializer)?;
    Ok(match value { 1 => 30, 2 => 55, 3 => 80, value => value.clamp(10, 100) })
}
fn default_music_flash_color() -> [u8; 3] { [255, 255, 255] }
fn default_music_rest_color() -> [u8; 3] { [0, 145, 255] }

impl Default for Prefs {
    fn default() -> Self {
        Prefs { sleep_lock: true, idle_min: 15, music_leds: false, music_source: bass_source(), music_auto_colors: true, music_sensitivity: normal_sensitivity(), music_mixer: false, music_flash_color: default_music_flash_color(), music_rest_color: default_music_rest_color() }
    }
}

pub fn want_sleep(p: &Prefs, locked: bool, idle_secs: u64) -> bool {
    (p.sleep_lock && locked) || (p.idle_min > 0 && idle_secs >= u64::from(p.idle_min) * 60)
}

pub fn load(path: &Path) -> Prefs {
    std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save(path: &Path, p: &Prefs) -> Result<(), String> {
    let json = serde_json::to_string_pretty(p).map_err(|e| e.to_string())?;
    crate::actions::write_atomic(path, json.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))
}

/// Sekunden seit der letzten Eingabe an diesem PC (Tastatur, Maus – auch Board-Tasten, die tippen).
#[cfg(windows)]
pub fn system_idle_secs() -> u64 {
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut info = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: Struktur mit gesetzter Größe, nur lesender Aufruf
    if unsafe { GetLastInputInfo(&mut info) } == 0 {
        return 0;
    }
    u64::from(unsafe { GetTickCount() }.wrapping_sub(info.dwTime)) / 1000
}

#[cfg(not(windows))]
pub fn system_idle_secs() -> u64 {
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schlaeft_bei_sperre_oder_nach_der_wartezeit() {
        let p = Prefs::default();
        assert!(want_sleep(&p, true, 0));
        assert!(!want_sleep(&p, false, 14 * 60 + 59));
        assert!(want_sleep(&p, false, 15 * 60));
        let off = Prefs { sleep_lock: false, idle_min: 0, ..Prefs::default() };
        assert!(!want_sleep(&off, true, 99_999));
    }

    #[test]
    fn einstellungen_laden_mit_standard() {
        let d = std::env::temp_dir().join(format!("mb-prefs-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&d);
        let f = d.join("prefs.json");
        let _ = std::fs::remove_file(&f);
        assert_eq!(load(&f), Prefs::default());
        std::fs::write(&f, r#"{"idle_min":5}"#).unwrap();
        assert_eq!(load(&f), Prefs { sleep_lock: true, idle_min: 5, ..Prefs::default() });
        save(&f, &Prefs { sleep_lock: false, idle_min: 30, ..Prefs::default() }).unwrap();
        assert_eq!(load(&f), Prefs { sleep_lock: false, idle_min: 30, ..Prefs::default() });
    }
}

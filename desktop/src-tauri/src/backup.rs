//! Sicherung: alles in eine JSON-Datei – Belegung samt LEDs, Aktionen, Profile, OLED-Bilder/-Designs, Sounds
//! inklusive Audiodateien – und wieder zurück (ersetzt alles).
use crate::actions::Actions;
use crate::keymap::Profile;
use crate::oled::OledCache;
use crate::sounds::Library;
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

const VERSION: u32 = 1;
const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Backup {
    /// Kennung + Version des Formats
    pub macroboard_backup: u32,
    pub config: Option<Value>,
    #[serde(default)]
    pub actions: Actions,
    #[serde(default)]
    pub profiles: Vec<Profile>,
    #[serde(default)]
    pub oled: OledCache,
    #[serde(default)]
    pub sounds: Library,
    /// Dateiname im sounds/-Ordner → Base64
    #[serde(default)]
    pub sound_files: BTreeMap<String, String>,
}

/// Sicherung zusammenstellen; fehlende Audiodateien werden übersprungen (Sound bleibt ohne Ton).
pub fn collect(config: Option<Value>, actions: Actions, profiles: Vec<Profile>, oled: OledCache, sounds: Library, dir: &Path) -> Backup {
    let sound_files = sounds
        .sounds
        .iter()
        .filter_map(|s| Some((s.file.clone(), B64.encode(std::fs::read(dir.join(&s.file)).ok()?))))
        .collect();
    Backup { macroboard_backup: VERSION, config, actions, profiles, oled, sounds, sound_files }
}

/// Nur ein schlichter Dateiname – nie ein Pfad aus der (fremden) Sicherungsdatei.
fn plain_name(name: &str) -> bool {
    const RESERVED: [&str; 22] = ["con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9",
        "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9"];
    let stem = name.split('.').next().unwrap_or("").to_ascii_lowercase();
    let ext_ok = Path::new(name).extension().and_then(|e| e.to_str()).is_some_and(|e| crate::sounds::EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()));
    !name.contains(['/', '\\', ':']) && !name.ends_with([' ', '.']) && !RESERVED.contains(&stem.as_str()) && ext_ok
        && Path::new(name).file_name().is_some_and(|f| f == name)
}

/// Datei lesen und prüfen; Fehler in Worten.
pub fn parse(bytes: &[u8]) -> Result<Backup, String> {
    let b: Backup = serde_json::from_slice(bytes).map_err(|e| format!("Keine MacroBoard-Sicherung ({e})"))?;
    if b.macroboard_backup == 0 {
        return Err("Keine MacroBoard-Sicherung".into());
    }
    if b.macroboard_backup > VERSION {
        return Err("Sicherung stammt aus einer neueren MacroBoard-Version".into());
    }
    if let Some(bad) = b.sounds.sounds.iter().map(|s| &s.file).chain(b.sound_files.keys()).find(|f| !plain_name(f)) {
        return Err(format!("Ungültiger Dateiname in der Sicherung: {bad}"));
    }
    // nur Audiodateien, die ein Sound auch benutzt – nie fremde Dateien in den Ordner schreiben
    if let Some(bad) = b.sound_files.keys().find(|f| !b.sounds.sounds.iter().any(|s| &s.file == *f)) {
        return Err(format!("Fremde Datei in der Sicherung: {bad}"));
    }
    Ok(b)
}

/// Audiodateien der Sicherung in `dir` schreiben.
/// Erst alles prüfen, dann schreiben: eine beschädigte Datei lässt den Ordner unangetastet.
pub fn write_sound_files(b: &Backup, dir: &Path) -> Result<(), String> {
    let files: Vec<(&String, Vec<u8>)> = b
        .sound_files
        .iter()
        .map(|(name, data)| B64.decode(data).map(|d| (name, d)).map_err(|_| format!("{name}: beschädigt")))
        .collect::<Result<_, _>>()?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for (name, bytes) in files {
        std::fs::write(dir.join(name), bytes).map_err(|e| format!("{name}: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sounds::Sound;

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("mb-backup-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn lib(file: &str) -> Library {
        Library { sounds: vec![Sound { id: "s1".into(), name: "Tada".into(), file: file.into(), volume: 0.5 }], master: 0.8, mirror: None }
    }

    #[test]
    fn roundtrip_with_sound_files() {
        let (a, b) = (tmp("a"), tmp("b"));
        std::fs::write(a.join("s1.mp3"), b"ID3abc").unwrap();
        let mut profiles = vec![Profile { id: "p".into(), name: "PS".into(), ..Default::default() }];
        profiles[0].exes.push("photoshop.exe".into());
        let backup = collect(Some(serde_json::json!({"keys": []})), Actions::default(), profiles, OledCache::default(), lib("s1.mp3"), &a);
        let bytes = serde_json::to_vec(&backup).unwrap();
        let back = parse(&bytes).unwrap();
        assert_eq!(back, backup);
        write_sound_files(&back, &b).unwrap();
        assert_eq!(std::fs::read(b.join("s1.mp3")).unwrap(), b"ID3abc");
        let _ = (std::fs::remove_dir_all(a), std::fs::remove_dir_all(b));
    }

    #[test]
    fn missing_sound_file_is_skipped() {
        let a = tmp("missing");
        assert!(collect(None, Actions::default(), vec![], OledCache::default(), lib("weg.mp3"), &a).sound_files.is_empty());
        let _ = std::fs::remove_dir_all(a);
    }

    #[test]
    fn rejects_foreign_or_dangerous_files() {
        assert!(parse(b"{}").is_err());
        assert!(parse(b"kaputt").is_err());
        assert!(parse(br#"{"macroboard_backup": 99}"#).is_err());
        for bad in ["../x.mp3", r"..\x.mp3", r"C:\x.mp3", "a/b.mp3", ".."] {
            let mut b = Backup { macroboard_backup: 1, ..Default::default() };
            b.sound_files.insert(bad.into(), "AA==".into());
            assert!(parse(&serde_json::to_vec(&b).unwrap()).is_err(), "{bad}");
            let b = Backup { macroboard_backup: 1, sounds: lib(bad), ..Default::default() };
            assert!(parse(&serde_json::to_vec(&b).unwrap()).is_err(), "{bad}");
        }
        assert!(parse(br#"{"macroboard_backup": 1}"#).is_ok());
        // fremde Dateien (nicht von einem Sound benutzt, falsche Endung) oder Gerätenamen nie schreiben
        for (file, used) in [("evil.exe", true), ("x.mp3", false), ("NUL.mp3", true), ("com3.wav", true), ("a.mp3.", true)] {
            let mut b = Backup { macroboard_backup: 1, sounds: if used { lib(file) } else { lib("s1.mp3") }, ..Default::default() };
            b.sound_files.insert(file.into(), "AA==".into());
            assert!(parse(&serde_json::to_vec(&b).unwrap()).is_err(), "{file}");
        }
    }

    #[test]
    fn broken_file_writes_nothing() {
        let d = tmp("broken");
        let mut b = Backup { macroboard_backup: 1, ..Default::default() };
        b.sound_files.insert("a.mp3".into(), "AA==".into());
        b.sound_files.insert("b.mp3".into(), "!!kaputt".into()); // write prüft selbst, auch ohne parse
        assert!(write_sound_files(&b, &d).is_err());
        assert!(!d.join("a.mp3").exists());
        let _ = std::fs::remove_dir_all(d);
    }
}

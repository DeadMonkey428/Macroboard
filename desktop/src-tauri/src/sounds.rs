//! Soundboard: Bibliothek (sounds.json + kopierte Dateien in sounds/) und Wiedergabe im eigenen Audio-Thread.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::time::Duration;

use crate::actions::Actions;

pub const EXTENSIONS: &[&str] = &["mp3", "wav", "ogg", "flac"];

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Sound {
    pub id: String,
    pub name: String,
    /// Dateiname im sounds/-Ordner
    pub file: String,
    #[serde(default = "one")]
    pub volume: f32,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Library {
    #[serde(default)]
    pub sounds: Vec<Sound>,
    #[serde(default = "one")]
    pub master: f32,
}

fn one() -> f32 {
    1.0
}

impl Default for Library {
    fn default() -> Self {
        Library { sounds: vec![], master: 1.0 }
    }
}

impl Library {
    /// Fehlt oder kaputt → leere Bibliothek (kaputte Datei bleibt als .bak liegen). Panikt nie.
    pub fn load(path: &Path) -> Library {
        let Ok(bytes) = std::fs::read(path) else { return Library::default() };
        serde_json::from_slice(&bytes).unwrap_or_else(|_| {
            let _ = std::fs::copy(path, path.with_extension("json.bak"));
            Library::default()
        })
    }

    /// Atomar: erst .tmp schreiben, dann umbenennen.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(&tmp, path)
    }

    /// Datei in `dir` kopieren (das Original darf danach verschwinden) und als neuen Sound eintragen.
    pub fn add(&mut self, dir: &Path, src: &Path) -> Result<Sound, String> {
        let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        if !EXTENSIONS.contains(&ext.as_str()) {
            return Err(format!("{}: nur MP3, WAV, OGG oder FLAC", src.display()));
        }
        let name = src.file_stem().and_then(|n| n.to_str()).unwrap_or("Sound").to_string();
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        let mut n = 0;
        let id = loop {
            let id = if n == 0 { format!("s{stamp}") } else { format!("s{stamp}_{n}") };
            if self.get(&id).is_none() {
                break id;
            }
            n += 1;
        };
        let file = format!("{id}.{ext}");
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        std::fs::copy(src, dir.join(&file)).map_err(|e| format!("{}: {e}", src.display()))?;
        let sound = Sound { id, name, file, volume: 1.0 };
        self.sounds.push(sound.clone());
        Ok(sound)
    }

    /// Eintrag und kopierte Datei löschen; false, wenn es den Sound nicht gibt.
    pub fn remove(&mut self, dir: &Path, id: &str) -> bool {
        let Some(i) = self.sounds.iter().position(|s| s.id == id) else { return false };
        let s = self.sounds.remove(i);
        let _ = std::fs::remove_file(dir.join(s.file));
        true
    }

    pub fn get(&self, id: &str) -> Option<&Sound> {
        self.sounds.iter().find(|s| s.id == id)
    }
}

/// Tasten ("0".."8"), die diesen Sound abspielen.
pub fn keys_with_sound(actions: &Actions, id: &str) -> Vec<String> {
    actions.keys.iter().filter(|(_, a)| a.kind == "sound" && a.target == id).map(|(k, _)| k.clone()).collect()
}

enum Cmd {
    Toggle { id: String, path: PathBuf, volume: f32, reply: Sender<Result<bool, String>> },
    Stop { id: String },
    StopAll,
    Playing { reply: Sender<Vec<String>> },
}

/// Wiedergabe in einem eigenen Thread (das Ausgabegerät von rodio darf den Thread nicht wechseln).
pub struct SoundPlayer {
    tx: Sender<Cmd>,
}

impl SoundPlayer {
    pub fn start() -> SoundPlayer {
        let (tx, rx) = channel::<Cmd>();
        std::thread::spawn(move || {
            let mut sink: Option<rodio::MixerDeviceSink> = None;
            let mut playing: HashMap<String, rodio::Player> = HashMap::new();
            for cmd in rx {
                playing.retain(|_, p| !p.empty());
                if playing.is_empty() {
                    // ponytail: Gerät neu öffnen, wenn nichts läuft – folgt so einem Wechsel des Standardgeräts
                    // (Headset ein/aus); kostet beim ersten Sound ein paar ms
                    sink = None;
                }
                match cmd {
                    Cmd::Toggle { id, path, volume, reply } => {
                        // nochmal gedrückt, während er läuft → stoppen (Player beim Fallenlassen still)
                        if playing.remove(&id).is_some() {
                            let _ = reply.send(Ok(false));
                            continue;
                        }
                        let r = start_sound(&mut sink, &path, volume).map(|p| {
                            playing.insert(id, p);
                            true
                        });
                        let _ = reply.send(r);
                    }
                    Cmd::Stop { id } => {
                        playing.remove(&id);
                    }
                    Cmd::StopAll => playing.clear(),
                    Cmd::Playing { reply } => {
                        let _ = reply.send(playing.keys().cloned().collect());
                    }
                }
            }
        });
        SoundPlayer { tx }
    }

    /// Abspielen bzw. stoppen, falls er schon läuft. Ok(true) = läuft jetzt.
    pub fn toggle(&self, id: &str, path: PathBuf, volume: f32) -> Result<bool, String> {
        let (reply, rx) = channel();
        self.tx
            .send(Cmd::Toggle { id: id.into(), path, volume: volume.clamp(0.0, 1.0), reply })
            .map_err(|_| "Audio-Wiedergabe läuft nicht".to_string())?;
        rx.recv_timeout(Duration::from_secs(5)).unwrap_or(Err("Audio-Wiedergabe antwortet nicht".into()))
    }

    pub fn stop(&self, id: &str) {
        let _ = self.tx.send(Cmd::Stop { id: id.into() });
    }

    pub fn stop_all(&self) {
        let _ = self.tx.send(Cmd::StopAll);
    }

    /// Ids der Sounds, die gerade laufen.
    pub fn playing(&self) -> Vec<String> {
        let (reply, rx) = channel();
        if self.tx.send(Cmd::Playing { reply }).is_err() {
            return Vec::new();
        }
        rx.recv_timeout(Duration::from_secs(1)).unwrap_or_default()
    }
}

fn start_sound(sink: &mut Option<rodio::MixerDeviceSink>, path: &Path, volume: f32) -> Result<rodio::Player, String> {
    if sink.is_none() {
        let mut s = rodio::DeviceSinkBuilder::open_default_sink().map_err(|e| format!("Kein Audio-Ausgabegerät: {e}"))?;
        s.log_on_drop(false);
        *sink = Some(s);
    }
    let file = std::fs::File::open(path).map_err(|e| format!("Sound-Datei fehlt: {e}"))?;
    let decoder = rodio::Decoder::try_from(file).map_err(|e| format!("Sound nicht lesbar: {e}"))?;
    let player = rodio::Player::connect_new(sink.as_ref().expect("oben geöffnet").mixer());
    player.set_volume(volume);
    player.append(decoder);
    Ok(player)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mb_snd_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn add_copies_file_and_gives_unique_ids() {
        let d = tmp("add");
        let src = d.join("Air Horn.MP3");
        std::fs::write(&src, b"abc").unwrap();
        let lib_dir = d.join("sounds");
        let mut lib = Library::default();
        let a = lib.add(&lib_dir, &src).unwrap();
        let b = lib.add(&lib_dir, &src).unwrap(); // gleiche Datei zweimal → zwei Sounds
        assert_eq!((a.name.as_str(), a.volume), ("Air Horn", 1.0));
        assert_ne!(a.id, b.id);
        assert_ne!(a.file, b.file);
        assert_eq!(std::fs::read(lib_dir.join(&a.file)).unwrap(), b"abc");
        std::fs::remove_file(&src).unwrap(); // Original weg → Kopie bleibt
        assert!(lib_dir.join(&b.file).exists());
        assert_eq!(lib.get(&b.id), Some(&b));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn finds_keys_playing_a_sound() {
        let mut a = Actions::default();
        let act = |kind: &str, target: &str| crate::actions::Action { kind: kind.into(), target: target.into(), args: String::new(), label: String::new() };
        a.keys.insert("1".into(), act("sound", "s1"));
        a.keys.insert("4".into(), act("sound", "s2"));
        a.keys.insert("6".into(), act("sound", "s1"));
        a.keys.insert("7".into(), act("open", "s1")); // Programm mit zufällig gleichem Ziel zählt nicht
        assert_eq!(keys_with_sound(&a, "s1"), vec!["1", "6"]);
    }

    /// Echtes Ausgabegerät nötig – von Hand: cargo test --lib -- --ignored plays_silent_wav
    #[test]
    #[ignore]
    fn plays_silent_wav_and_toggles_off() {
        let d = tmp("play");
        let p = d.join("still.wav");
        let samples = 8000u32; // 1 s Stille, 8 kHz, 16 bit mono
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + samples * 2).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&[16, 0, 0, 0, 1, 0, 1, 0]);
        wav.extend_from_slice(&8000u32.to_le_bytes());
        wav.extend_from_slice(&16000u32.to_le_bytes());
        wav.extend_from_slice(&[2, 0, 16, 0]);
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(samples * 2).to_le_bytes());
        wav.resize(wav.len() + samples as usize * 2, 0);
        std::fs::write(&p, wav).unwrap();
        let player = SoundPlayer::start();
        assert_eq!(player.toggle("a", p.clone(), 1.0), Ok(true));
        assert_eq!(player.playing(), vec!["a".to_string()]);
        assert_eq!(player.toggle("a", p.clone(), 1.0), Ok(false)); // nochmal = stoppen
        assert!(player.playing().is_empty());
        assert_eq!(player.toggle("a", p.clone(), 1.0), Ok(true));
        player.stop("a"); // gelöscht, während er läuft
        assert!(player.playing().is_empty());
        std::fs::write(d.join("kaputt.mp3"), b"kein mp3").unwrap();
        assert!(player.toggle("b", d.join("kaputt.mp3"), 1.0).unwrap_err().contains("nicht lesbar"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn playing_is_empty_without_sounds() {
        assert!(SoundPlayer::start().playing().is_empty());
    }

    #[test]
    fn add_rejects_other_files() {
        let d = tmp("rej");
        std::fs::write(d.join("notiz.txt"), b"x").unwrap();
        let mut lib = Library::default();
        assert!(lib.add(&d.join("sounds"), &d.join("notiz.txt")).is_err());
        assert!(lib.add(&d.join("sounds"), &d.join("fehlt.mp3")).is_err());
        assert!(lib.sounds.is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn remove_deletes_file_and_entry() {
        let d = tmp("rm");
        std::fs::write(d.join("a.wav"), b"x").unwrap();
        let mut lib = Library::default();
        let s = lib.add(&d.join("sounds"), &d.join("a.wav")).unwrap();
        assert!(lib.remove(&d.join("sounds"), &s.id));
        assert!(!d.join("sounds").join(&s.file).exists());
        assert!(lib.sounds.is_empty());
        assert!(!lib.remove(&d.join("sounds"), &s.id));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn save_load_roundtrip_and_corrupt_file_is_empty() {
        let d = tmp("io");
        let p = d.join("sounds.json");
        assert_eq!(Library::load(&p), Library::default()); // fehlt
        let mut lib = Library::default();
        lib.master = 0.5;
        lib.sounds.push(Sound { id: "x".into(), name: "X".into(), file: "x.mp3".into(), volume: 0.3 });
        lib.save(&p).unwrap();
        assert_eq!(Library::load(&p), lib);
        std::fs::write(&p, b"{kaputt").unwrap();
        assert_eq!(Library::load(&p), Library::default());
        let _ = std::fs::remove_dir_all(&d);
    }
}

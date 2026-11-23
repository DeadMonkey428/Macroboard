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
    /// Zweites Ausgabegerät (Name), z. B. „CABLE Input“ von VB-Cable – so hören andere im Voice-Chat die Sounds
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mirror: Option<String>,
}

fn one() -> f32 {
    1.0
}

impl Default for Library {
    fn default() -> Self {
        Library { sounds: vec![], master: 1.0, mirror: None }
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

/// Slots (`3`, `3.hold`, `L3`…), die diesen Sound abspielen.
pub fn keys_with_sound(actions: &Actions, id: &str) -> Vec<String> {
    actions.keys.iter().filter(|(_, a)| a.kind == "sound" && a.target == id).map(|(k, _)| k.clone()).collect()
}

enum Cmd {
    Toggle { id: String, path: PathBuf, volume: f32, mirror: Option<String>, reply: Sender<Result<bool, String>> },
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
            let mut mirror_sink: Option<(String, rodio::MixerDeviceSink)> = None;
            let mut playing: HashMap<String, Vec<rodio::Player>> = HashMap::new();
            for cmd in rx {
                playing.retain(|_, p| p.iter().any(|p| !p.empty()));
                if playing.is_empty() {
                    // ponytail: Geräte neu öffnen, wenn nichts läuft – folgt so einem Wechsel des Standardgeräts
                    // (Headset ein/aus); kostet beim ersten Sound ein paar ms
                    sink = None;
                    mirror_sink = None;
                }
                match cmd {
                    Cmd::Toggle { id, path, volume, mirror, reply } => {
                        // nochmal gedrückt, während er läuft → stoppen (Player beim Fallenlassen still)
                        if playing.remove(&id).is_some() {
                            let _ = reply.send(Ok(false));
                            continue;
                        }
                        let main = match open_default(&mut sink).and_then(|s| start_sound(s, &path, volume)) {
                            Ok(p) => p,
                            Err(e) => {
                                let _ = reply.send(Err(e));
                                continue;
                            }
                        };
                        let mut players = vec![main];
                        // Zweitgerät: fehlt es, läuft der Sound trotzdem – mit Hinweis
                        let r = match mirror {
                            Some(name) => open_named(&mut mirror_sink, &name)
                                .and_then(|s| start_sound(s, &path, volume))
                                .map(|p| players.push(p))
                                .map(|_| true)
                                .map_err(|e| format!("Läuft nur am Lautsprecher – {e}")),
                            None => Ok(true),
                        };
                        playing.insert(id, players);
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

    /// Abspielen bzw. stoppen, falls er schon läuft (auf dem Standardgerät und ggf. dem Zweitgerät `mirror`).
    /// Ok(true) = läuft jetzt.
    pub fn toggle(&self, id: &str, path: PathBuf, volume: f32, mirror: Option<String>) -> Result<bool, String> {
        let (reply, rx) = channel();
        self.tx
            .send(Cmd::Toggle { id: id.into(), path, volume: volume.clamp(0.0, 1.0), mirror, reply })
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

fn open_default(sink: &mut Option<rodio::MixerDeviceSink>) -> Result<&rodio::MixerDeviceSink, String> {
    if sink.is_none() {
        let mut s = rodio::DeviceSinkBuilder::open_default_sink().map_err(|e| format!("Kein Audio-Ausgabegerät: {e}"))?;
        s.log_on_drop(false);
        *sink = Some(s);
    }
    Ok(sink.as_ref().expect("oben geöffnet"))
}

/// Ausgabegerät nach Namen öffnen (bleibt offen, solange derselbe Name gewünscht ist).
fn open_named<'a>(sink: &'a mut Option<(String, rodio::MixerDeviceSink)>, name: &str) -> Result<&'a rodio::MixerDeviceSink, String> {
    use rodio::cpal::traits::HostTrait;
    if sink.as_ref().is_none_or(|(n, _)| n != name) {
        let dev = rodio::cpal::default_host()
            .output_devices()
            .map_err(|e| e.to_string())?
            .find(|d| d.to_string() == name)
            .ok_or_else(|| format!("Gerät „{name}“ nicht gefunden"))?;
        let mut s = rodio::DeviceSinkBuilder::from_device(dev)
            .and_then(|b| b.open_stream())
            .map_err(|e| format!("„{name}“: {e}"))?;
        s.log_on_drop(false);
        *sink = Some((name.to_string(), s));
    }
    Ok(&sink.as_ref().expect("oben geöffnet").1)
}

/// Namen aller Ausgabegeräte (für die Auswahl des Zweitgeräts).
pub fn output_devices() -> Vec<String> {
    use rodio::cpal::traits::HostTrait;
    let mut v: Vec<String> = rodio::cpal::default_host().output_devices().map(|d| d.map(|d| d.to_string()).collect()).unwrap_or_default();
    v.sort();
    v.dedup();
    v
}

fn start_sound(sink: &rodio::MixerDeviceSink, path: &Path, volume: f32) -> Result<rodio::Player, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("Sound-Datei fehlt: {e}"))?;
    let decoder = rodio::Decoder::try_from(file).map_err(|e| format!("Sound nicht lesbar: {e}"))?;
    let player = rodio::Player::connect_new(sink.mixer());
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
        let act = |kind: &str, target: &str| crate::actions::Action { kind: kind.into(), target: target.into(), ..Default::default() };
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
        assert_eq!(player.toggle("a", p.clone(), 1.0, None), Ok(true));
        assert_eq!(player.playing(), vec!["a".to_string()]);
        assert_eq!(player.toggle("a", p.clone(), 1.0, None), Ok(false)); // nochmal = stoppen
        assert!(player.playing().is_empty());
        assert_eq!(player.toggle("a", p.clone(), 1.0, None), Ok(true));
        player.stop("a"); // gelöscht, während er läuft
        assert!(player.playing().is_empty());
        std::fs::write(d.join("kaputt.mp3"), b"kein mp3").unwrap();
        assert!(player.toggle("b", d.join("kaputt.mp3"), 1.0, None).unwrap_err().contains("nicht lesbar"));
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
        lib.mirror = Some("CABLE Input (VB-Audio Virtual Cable)".into());
        lib.sounds.push(Sound { id: "x".into(), name: "X".into(), file: "x.mp3".into(), volume: 0.3 });
        lib.save(&p).unwrap();
        assert_eq!(Library::load(&p), lib);
        std::fs::write(&p, b"{kaputt").unwrap();
        assert_eq!(Library::load(&p), Library::default());
        std::fs::write(&p, br#"{"sounds":[],"master":1.0}"#).unwrap(); // alte Datei ohne Zweitgerät
        assert_eq!(Library::load(&p).mirror, None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    #[ignore] // von Hand: Ausgabegeräte auflisten
    fn lists_output_devices() {
        eprintln!("{:?}", output_devices());
    }
}

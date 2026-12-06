//! Zustand der App und Hintergrund-Threads: Board-Verbindung, Autosave, PC-Aktionen.
//! Alles hier lebt unabhängig vom Fenster (das wird beim Schließen in den Tray zerstört).
use crate::actions::{self, Action, Actions};
use crate::audio::AudioMonitor;
use crate::status::{self, Audio};
use crate::autosave::{Autosave, Out};
use crate::board::{self, BoardError, Event, PortInfo, Request};
use crate::backup;
use crate::fwupdate;
use crate::keymap::{self, Profile};
use crate::macros;
use crate::oled_live::{self, Widget};
use crate::pcinfo::{self, CpuMeter, NowPlaying};
use base64::Engine;
use crate::oled::{face_of, OledCache, SyncGate};
use crate::sounds::{self, Library, SoundPlayer};
use serde::Serialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};

const RESCAN_EVERY: Duration = Duration::from_secs(2);
const TIMER_TICK: Duration = Duration::from_millis(50);

#[derive(Clone, Debug, Default, Serialize)]
pub struct State {
    /// "searching" | "connected" | "too_old" | "lost"
    pub connection: String,
    pub port: Option<String>,
    pub fw: Option<String>,
    /// (Effekt-Uhr des Boards in ms, Unix-ms beim Empfang) – für die Vorschau im Gleichtakt
    pub time_ms_at: Option<(u64, u64)>,
    /// Gerade aktiver Mixer-Effekt (für Status und Vorschau in der Oberfläche).
    pub music_mixer_effect: Option<String>,
    pub config: Option<Value>,
    pub actions: Actions,
    pub dirty: bool,
    /// Letzter Fehler (z. B. Programm nicht gefunden) – sichtbar, auch wenn das Fenster erst später geöffnet wird
    pub last_error: Option<String>,
    /// Tasten mit OLED (vom Board, Protokoll v3)
    pub displays: Vec<u8>,
    /// Board im Update-Modus: Icons werden angezeigt, aber nicht gespeichert
    pub update_mode: bool,
    pub test_mode: bool,
    /// v4: konfigurierte OLED-Plätze
    pub oled_slots: Vec<u8>,
    pub proto: Option<u32>,
    /// Eigene OLED-Designs (Editor-Dokumente) je Taste
    pub oled_custom: std::collections::BTreeMap<u8, Value>,
    /// Soundboard-Bibliothek (Sounds + Gesamtlautstärke)
    pub sounds: Library,
    /// Mikro/Lautsprecher stumm? (Windows)
    pub audio: Audio,
    /// Status-Licht je Taste (Protokoll v7), auch für die Vorschau
    pub status_leds: Vec<Option<[u8; 3]>>,
    /// Programm-Profile (v8); aktiv = id des gerade geltenden, None = Standard-Belegung
    pub profiles: Vec<Profile>,
    pub active_profile: Option<String>,
    /// zuletzt aktives fremdes Programm (exe) – „Programm hinzufügen“ in der Oberfläche
    pub last_exe: Option<String>,
    /// Live-Anzeige je OLED-Taste (v8)
    pub oled_live: std::collections::BTreeMap<u8, Widget>,
    /// Umschalt-Tasten mit Tasten-Kombination: Zustand B aktiv? (nur RAM)
    pub toggles: status::Toggles,
    /// Ruhezustand: Einstellungen und ob das Board gerade schläft
    pub prefs: crate::sleep::Prefs,
    pub asleep: bool,
    /// Profil fest eingestellt (Tray): None = automatisch, Some("") = Standard, Some(id)
    pub profile_pin: Option<String>,
}

impl State {
    /// Belegung und Aktionen, die gerade am Board gelten (aktives Profil oder Standard).
    fn active_map(&self) -> (&Value, &Actions) {
        static NULL: Value = Value::Null;
        match self.active_profile.as_ref().and_then(|id| self.profiles.iter().find(|p| &p.id == id)) {
            Some(p) => (&p.config, &p.actions),
            None => (self.config.as_ref().unwrap_or(&NULL), &self.actions),
        }
    }
}

pub struct Shared {
    pub state: Mutex<State>,
    autosave: Mutex<Autosave>,
    requests: Mutex<Option<Sender<Request>>>,
    actions_path: PathBuf,
    oled: Mutex<OledCache>,
    oled_path: PathBuf,
    oled_sync: SyncGate,
    sounds_path: PathBuf,
    sounds_dir: PathBuf,
    player: SoundPlayer,
    audio: AudioMonitor,
    /// Zuletzt ans Board geschickte Status-Farben; None = nach dem Verbinden neu schicken
    status_sent: Mutex<Option<Vec<Option<[u8; 3]>>>>,
    prefs_path: PathBuf,
    /// Inhalt des zuletzt gebauten Tray-Menüs
    tray_sig: Mutex<String>,
    /// zuletzt ans Board geschickter Ruhezustand (None = unbekannt, z. B. nach Verbinden)
    sleep_sent: Mutex<Option<bool>>,
    /// letzter Tastendruck am Board – auch host-Tasten, die am PC keine Eingabe erzeugen
    last_key: Mutex<Instant>,
    profiles_path: PathBuf,
    /// Zuletzt ans Board geschicktes Profil (Some(None) = Standard); None = neu schicken
    profile_sent: Mutex<Option<Option<String>>>,
    /// Ein Makro läuft – ein weiterer Druck startet es nicht doppelt
    macro_busy: AtomicBool,
    now_playing: NowPlaying,
    cpu: Mutex<(CpuMeter, Option<f32>)>,
    /// Was die Displays gerade live zeigen (Taste → Bild); fehlt = gespeichertes Icon
    live_sent: Mutex<std::collections::BTreeMap<u8, Vec<u8>>>,
    rescan: AtomicBool,
    started: Instant,
}

pub fn unix_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

impl Shared {
    pub fn new(actions_path: PathBuf) -> Arc<Self> {
        let actions = actions::load(&actions_path);
        let oled_path = actions_path.with_file_name("oled_icons.json");
        let oled = OledCache::load(&oled_path);
        let oled_custom = oled.custom_docs();
        let oled_live = oled.live_map();
        let sounds_path = actions_path.with_file_name("sounds.json");
        let sounds = Library::load(&sounds_path);
        let profiles_path = actions_path.with_file_name("profiles.json");
        let profiles = keymap::load(&profiles_path);
        let prefs_path = actions_path.with_file_name("prefs.json");
        let prefs = crate::sleep::load(&prefs_path);
        let audio = AudioMonitor::start();
        let audio_error = if prefs.music_leds { audio.set_music_capture(true).err() } else { None };
        Arc::new(Shared {
            state: Mutex::new(State { connection: "searching".into(), actions, oled_custom, oled_live, sounds, profiles, prefs, last_error: audio_error, ..Default::default() }),
            prefs_path,
            tray_sig: Mutex::new(String::new()),
            sleep_sent: Mutex::new(None),
            last_key: Mutex::new(Instant::now()),
            now_playing: NowPlaying::start(),
            cpu: Mutex::new((CpuMeter::default(), None)),
            live_sent: Mutex::new(Default::default()),
            profiles_path,
            profile_sent: Mutex::new(None),
            macro_busy: AtomicBool::new(false),
            sounds_dir: actions_path.with_file_name("sounds"),
            sounds_path,
            player: SoundPlayer::start(),
            audio,
            status_sent: Mutex::new(None),
            autosave: Mutex::new(Autosave::new()),
            requests: Mutex::new(None),
            actions_path,
            oled: Mutex::new(oled),
            oled_path,
            oled_sync: SyncGate::default(),
            rescan: AtomicBool::new(true),
            started: Instant::now(),
        })
    }

    fn now(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    fn emit_state(&self, app: &AppHandle) {
        let s = self.state.lock().unwrap().clone();
        self.refresh_tray(app, &s);
        let _ = app.emit("state", s);
    }

    /// Tray-Menü neu bauen, wenn sich Status, Profile oder Test-Modus geändert haben.
    pub fn refresh_tray(&self, app: &AppHandle, s: &State) {
        let sig = crate::tray::signature(s);
        if *self.tray_sig.lock().unwrap() == sig {
            return;
        }
        let Some(tray) = app.tray_by_id("tray") else { return }; // noch nicht gebaut – später erneut
        // ohne gehaltene Sperre bauen: Tauri erledigt das auf dem Hauptthread und wartet darauf
        if let Ok(menu) = crate::tray::build(app, s) {
            let _ = tray.set_menu(Some(menu));
            *self.tray_sig.lock().unwrap() = sig;
        }
    }

    /// Tray-Menü beim nächsten Abgleich sicher neu bauen (Häkchen nach einem Klick).
    pub fn forget_tray(&self) {
        self.tray_sig.lock().unwrap().clear();
    }

    pub fn snapshot(&self) -> State {
        self.state.lock().unwrap().clone()
    }

    /// Profil fest einstellen (Tray, Oberfläche) oder zurück auf automatisch.
    pub fn set_profile_pin(&self, app: &AppHandle, pin: Option<String>) {
        self.state.lock().unwrap().profile_pin = pin;
        self.sync_profile(app);
        self.emit_state(app);
    }

    /// Anfrage ans Board schicken; Antwort kommt auf dem zurückgegebenen Kanal (oder nie, wenn getrennt).
    fn send(&self, msg: Value) -> Option<Receiver<Result<Value, BoardError>>> {
        self.send_with(msg, board::REQUEST_TIMEOUT)
    }

    fn send_with(&self, msg: Value, timeout: Duration) -> Option<Receiver<Result<Value, BoardError>>> {
        let (tx, rx) = mpsc::channel();
        let guard = self.requests.lock().unwrap();
        guard.as_ref()?.send(Request { msg, timeout, reply: tx }).ok()?;
        Some(rx)
    }

    fn send_config(&self, save: bool) -> Option<Receiver<Result<Value, BoardError>>> {
        let config = self.state.lock().unwrap().config.clone()?;
        self.send(json!({"cmd": "set_config", "config": config, "save": save}))
    }

    // --- Befehle der Oberfläche ---

    pub fn set_config(&self, app: &AppHandle, config: Value) {
        {
            let mut s = self.state.lock().unwrap();
            s.config = Some(config);
            s.dirty = true;
        }
        self.autosave.lock().unwrap().changed(self.now());
        self.emit_state(app);
    }

    // --- Soundboard ---

    /// Bibliothek ändern, speichern, Oberfläche informieren.
    fn edit_sounds<T>(&self, app: &AppHandle, f: impl FnOnce(&mut Library) -> T) -> Result<T, String> {
        let (r, lib) = {
            let mut s = self.state.lock().unwrap();
            let r = f(&mut s.sounds);
            (r, s.sounds.clone())
        };
        self.emit_state(app);
        lib.save(&self.sounds_path).map_err(|e| format!("Sounds nicht gespeichert: {e}"))?;
        Ok(r)
    }

    /// Dateien hinzufügen; liefert die IDs der neuen Sounds. Fehlerhafte Dateien werden gemeldet, die übrigen trotzdem übernommen.
    pub fn add_sounds(&self, app: &AppHandle, paths: Vec<String>) -> Result<Vec<String>, String> {
        let dir = self.sounds_dir.clone();
        let (ids, errors) = self.edit_sounds(app, |lib| {
            let (mut ids, mut errors) = (vec![], vec![]);
            for p in &paths {
                match lib.add(&dir, std::path::Path::new(p)) {
                    Ok(s) => ids.push(s.id),
                    Err(e) => errors.push(e),
                }
            }
            (ids, errors)
        })?;
        if !errors.is_empty() {
            self.report_error(app, errors.join("; "));
        }
        Ok(ids)
    }

    /// Sound löschen; Slots, die ihn abspielen, werden geleert – in der Standard-Belegung und in allen Profilen.
    pub fn remove_sound(&self, app: &AppHandle, id: String) -> Result<(), String> {
        let dir = self.sounds_dir.clone();
        self.player.stop(&id); // läuft er noch, verstummt er mit dem Löschen
        self.edit_sounds(app, |lib| lib.remove(&dir, &id))?;
        let (slots, config) = {
            let s = self.state.lock().unwrap();
            (sounds::keys_with_sound(&s.actions, &id), s.config.clone())
        };
        if !slots.is_empty() {
            if let Some(mut config) = config {
                for k in &slots {
                    keymap::clear_slot(&mut config, k);
                }
                self.set_config(app, config);
            }
            for k in slots {
                self.set_action(app, k, None)?;
            }
        }
        let touched = {
            let mut s = self.state.lock().unwrap();
            let mut touched = false;
            for p in &mut s.profiles {
                for k in sounds::keys_with_sound(&p.actions, &id) {
                    keymap::clear_slot(&mut p.config, &k);
                    p.actions.keys.remove(&k);
                    touched = true;
                }
            }
            touched
        };
        if touched {
            self.edit_profiles(app, |_| ())?;
        }
        Ok(())
    }

    // --- Sicherung ---

    /// Alles in eine Datei schreiben (Belegung, Aktionen, Profile, OLED, Sounds samt Audio).
    pub fn export_backup(&self, path: &std::path::Path) -> Result<String, String> {
        // erst kopieren, dann ohne Sperre die Audiodateien lesen – sonst stünde die App so lange still
        let (config, actions, profiles, sounds) = {
            let s = self.state.lock().unwrap();
            (s.config.clone(), s.actions.clone(), s.profiles.clone(), s.sounds.clone())
        };
        if config.is_none() {
            return Err("Board erst verbinden – die Belegung liegt im Board und gehört in die Sicherung.".into());
        }
        let oled = self.oled.lock().unwrap().clone();
        let b = backup::collect(config, actions, profiles, oled, sounds, &self.sounds_dir);
        let bytes = serde_json::to_vec(&b).map_err(|e| e.to_string())?;
        actions::write_atomic(path, &bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(format!("Gesichert: {} Sounds, {} Profile ({} KB).", b.sounds.sounds.len(), b.profiles.len(), bytes.len() / 1024))
    }

    /// Sicherung einspielen – ersetzt alles; die Belegung geht wie eine Änderung ans Board (Autosave).
    pub fn import_backup(self: &Arc<Self>, app: &AppHandle, path: &std::path::Path) -> Result<String, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let b = backup::parse(&bytes)?;
        self.player.stop_all();
        backup::write_sound_files(&b, &self.sounds_dir)?;
        {
            let mut s = self.state.lock().unwrap();
            s.actions = b.actions.clone();
            s.profiles = b.profiles.clone();
            s.sounds = b.sounds.clone();
            s.oled_custom = b.oled.custom_docs();
            s.oled_live = b.oled.live_map();
        }
        *self.oled.lock().unwrap() = b.oled.clone();
        let errors: Vec<String> = [
            actions::save(&self.actions_path, &b.actions).err().map(|e| format!("Aktionen: {e}")),
            keymap::save(&self.profiles_path, &b.profiles).err().map(|e| format!("Profile: {e}")),
            b.sounds.save(&self.sounds_path).err().map(|e| format!("Sounds: {e}")),
            b.oled.save(&self.oled_path).err().map(|e| format!("OLED: {e}")),
        ]
        .into_iter()
        .flatten()
        .collect();
        *self.profile_sent.lock().unwrap() = None;
        self.clear_live(app);
        match b.config {
            Some(c) => self.set_config(app, c), // emittiert den Zustand und speichert aufs Board
            None => self.emit_state(app),
        }
        self.sync_oled_bg(app);
        if !errors.is_empty() {
            return Err(format!("Teilweise eingespielt – nicht gespeichert: {}", errors.join("; ")));
        }
        Ok(format!("Eingespielt: {} Sounds, {} Profile.", b.sounds.sounds.len(), b.profiles.len()))
    }

    // --- Profile (v8) ---

    /// Profil anlegen oder ersetzen (gleiche id).
    pub fn save_profile(&self, app: &AppHandle, mut profile: Profile) -> Result<(), String> {
        let mut exes: Vec<String> = profile.exes.iter().map(|e| keymap::exe_name(e.trim())).filter(|e| !e.is_empty()).collect();
        exes.dedup();
        profile.exes = exes;
        self.edit_profiles(app, |list| match list.iter_mut().find(|p| p.id == profile.id) {
            Some(p) => *p = profile,
            None => list.push(profile),
        })
    }

    pub fn delete_profile(&self, app: &AppHandle, id: String) -> Result<(), String> {
        {
            let mut s = self.state.lock().unwrap();
            if s.profile_pin.as_deref() == Some(id.as_str()) {
                s.profile_pin = None; // fest eingestelltes Profil weg → wieder automatisch
            }
        }
        self.edit_profiles(app, |list| list.retain(|p| p.id != id))
    }

    fn edit_profiles(&self, app: &AppHandle, f: impl FnOnce(&mut Vec<Profile>)) -> Result<(), String> {
        let list = {
            let mut s = self.state.lock().unwrap();
            f(&mut s.profiles);
            s.profiles.clone()
        };
        *self.profile_sent.lock().unwrap() = None; // aktives Profil evtl. geändert → beim nächsten Takt neu schicken
        self.emit_state(app);
        keymap::save(&self.profiles_path, &list).map_err(|e| format!("Profile nicht gespeichert: {e}"))
    }

    /// Vordergrundprogramm prüfen; passt ein Profil, gilt es am Board (v8). Das eigene Fenster zählt nicht –
    /// sonst fiele das Profil beim Bearbeiten in MacroBoard immer auf Standard zurück.
    fn sync_profile(&self, app: &AppHandle) {
        let fg = keymap::foreground();
        let (changed, msg) = {
            let mut s = self.state.lock().unwrap();
            let mut changed = false;
            if let Some((pid, exe)) = fg
                && pid != std::process::id()
                && exe != "lockapp.exe" // Sperrbildschirm ist kein Programm für Profile
                && s.last_exe.as_deref() != Some(exe.as_str())
            {
                s.last_exe = Some(exe);
                changed = true;
            }
            let v8 = s.connection == "connected" && s.proto.unwrap_or(0) >= 8;
            let profile = keymap::pick_profile(&s.profiles, s.profile_pin.as_deref(), s.last_exe.as_deref()).filter(|_| v8);
            let active = profile.map(|p| p.id.clone());
            let msg = profile.map(Profile::set_profile_msg).unwrap_or_else(|| json!({"cmd": "set_profile", "keys": null}));
            if active != s.active_profile {
                s.active_profile = active.clone();
                changed = true;
            }
            (changed, v8.then_some((active, msg)))
        };
        if changed {
            self.emit_state(app);
        }
        if let Some((active, msg)) = msg {
            let mut sent = self.profile_sent.lock().unwrap();
            if sent.as_ref() != Some(&active) && self.send(msg).is_some() {
                *sent = Some(active);
            }
        }
    }

    /// Name und/oder Lautstärke eines Sounds ändern.
    pub fn update_sound(&self, app: &AppHandle, id: String, name: Option<String>, volume: Option<f32>) -> Result<(), String> {
        self.edit_sounds(app, |lib| {
            if let Some(s) = lib.sounds.iter_mut().find(|s| s.id == id) {
                if let Some(n) = name.map(|n| n.trim().to_string()).filter(|n| !n.is_empty()) {
                    s.name = n;
                }
                if let Some(v) = volume {
                    s.volume = v.clamp(0.0, 1.0);
                }
            }
        })
    }

    pub fn set_sound_master(&self, app: &AppHandle, volume: f32) -> Result<(), String> {
        self.edit_sounds(app, |lib| lib.master = volume.clamp(0.0, 1.0))
    }

    /// Zweites Ausgabegerät für Sounds (virtuelles Mikro), None = nur Lautsprecher.
    pub fn set_sound_mirror(&self, app: &AppHandle, device: Option<String>) -> Result<(), String> {
        self.player.stop_all(); // laufende Sounds hängen noch am alten Gerät
        self.edit_sounds(app, |lib| lib.mirror = device.filter(|d| !d.is_empty()))
    }

    /// Sound abspielen bzw. stoppen, falls er läuft. Ok(true) = läuft jetzt.
    pub fn toggle_sound(&self, id: &str) -> Result<bool, String> {
        let (path, volume, mirror) = {
            let s = self.state.lock().unwrap();
            let snd = s.sounds.get(id).ok_or("Sound nicht mehr in der Bibliothek")?;
            (self.sounds_dir.join(&snd.file), snd.volume * s.sounds.master, s.sounds.mirror.clone())
        };
        self.player.toggle(id, path, volume, mirror)
    }

    pub fn stop_sounds(&self) {
        self.player.stop_all();
    }

    pub fn playing_sounds(&self) -> Vec<String> {
        self.player.playing()
    }

    /// Aktion der Standard-Belegung für einen Slot (`3`, `3.hold`, `L3`…) setzen oder löschen.
    pub fn set_action(&self, app: &AppHandle, slot: String, action: Option<Action>) -> Result<(), String> {
        if keymap::parse_slot(&slot).is_none() {
            return Err(format!("Unbekannter Slot {slot}"));
        }
        let actions = {
            let mut s = self.state.lock().unwrap();
            match action {
                Some(a) => s.actions.keys.insert(slot, a),
                None => s.actions.keys.remove(&slot),
            };
            s.actions.clone()
        };
        let r = actions::save(&self.actions_path, &actions).map_err(|e| format!("Aktionen nicht gespeichert: {e}"));
        self.emit_state(app);
        r
    }

    /// Oberfläche hat für Taste `key` ein OLED-Bild gezeichnet (aus Belegung `entry` + Aktion).
    pub fn set_oled_icon(self: &Arc<Self>, app: &AppHandle, key: u8, entry: Value, action: Option<Action>, data: String) {
        {
            let mut c = self.oled.lock().unwrap();
            c.set(key, face_of(&entry, action.as_ref()), data);
            if let Err(e) = c.save(&self.oled_path) {
                eprintln!("oled_icons.json nicht gespeichert: {e}");
            }
        }
        self.sync_oled_bg(app);
    }

    /// Eigenes Design aus dem OLED-Editor speichern (`None` = zurück auf automatisch) und ans Board schicken.
    pub fn set_oled_custom(self: &Arc<Self>, app: &AppHandle, key: u8, design: Option<(Value, String)>) {
        let docs = {
            let mut c = self.oled.lock().unwrap();
            c.set_custom(key, design);
            if let Err(e) = c.save(&self.oled_path) {
                eprintln!("oled_icons.json nicht gespeichert: {e}");
            }
            c.custom_docs()
        };
        self.state.lock().unwrap().oled_custom = docs;
        self.emit_state(app);
        self.sync_oled_bg(app);
    }

    /// Live-Anzeige für eine OLED-Taste wählen (None = wieder das Icon).
    pub fn set_oled_live(&self, app: &AppHandle, key: u8, widget: Option<Widget>) {
        let live = {
            let mut c = self.oled.lock().unwrap();
            c.set_live(key, widget);
            if let Err(e) = c.save(&self.oled_path) {
                eprintln!("oled_icons.json nicht gespeichert: {e}");
            }
            c.live_map()
        };
        self.state.lock().unwrap().oled_live = live;
        self.emit_state(app);
        self.sync_live(app);
    }

    /// Live-Bilder vergessen (Board zeigt nach Trennen/Neustart wieder seine Icons) – auch in der Vorschau.
    fn clear_live(&self, app: &AppHandle) {
        for k in std::mem::take(&mut *self.live_sent.lock().unwrap()).into_keys() {
            let _ = app.emit("oled_live", json!({"key": k, "data": null}));
        }
    }

    /// Was die Displays gerade live zeigen (für die Vorschau nach dem Öffnen des Fensters).
    pub fn live_images(&self) -> std::collections::BTreeMap<u8, String> {
        let b64 = base64::engine::general_purpose::STANDARD;
        self.live_sent.lock().unwrap().iter().map(|(k, v)| (*k, b64.encode(v))).collect()
    }

    /// Live-Bilder (v8, show_icon – nur RAM, schnell): Widgets je Taste und „STUMM“ auf Mikro-Tasten.
    /// Geschickt wird nur, was sich geändert hat; die Oberfläche bekommt dasselbe Bild für die Vorschau.
    fn sync_live(&self, app: &AppHandle) {
        let plan: Vec<(u8, Option<Vec<u8>>)> = {
            let s = self.state.lock().unwrap();
            if s.connection != "connected" || s.proto.unwrap_or(0) < 8 || s.displays.is_empty() {
                return;
            }
            let (map, actions) = s.active_map();
            self.now_playing.want(s.oled_live.values().any(|w| *w == Widget::Song));
            let info = (!s.oled_live.is_empty()).then(|| oled_live::Info {
                time: pcinfo::local_time(),
                cpu: self.cpu.lock().unwrap().1,
                volume: s.audio.volume,
                speaker_muted: s.audio.speaker == Some(true),
                song: self.now_playing.get(),
            });
            s.displays
                .iter()
                .map(|&k| {
                    let tog = actions.keys.get(&k.to_string()).filter(|_| map["keys"][k as usize]["type"] == "host").and_then(|a| {
                        let on = status::toggle_on(a, &k.to_string(), s.audio, &s.toggles)?;
                        Some(oled_live::toggle_label(&a.states.get(on as usize)?.label, on))
                    });
                    let img = match (s.oled_live.get(&k), &info) {
                        (Some(w), Some(i)) => Some(oled_live::render(*w, i)),
                        _ if tog.is_some() => tog,
                        _ if status::is_mic_key(map, actions, k as usize) && s.audio.mic == Some(true) => Some(oled_live::mic_muted()),
                        _ => None,
                    };
                    (k, img)
                })
                .collect()
        };
        let mut sent = self.live_sent.lock().unwrap();
        for (k, img) in plan {
            if sent.get(&k) == img.as_ref() {
                continue;
            }
            let data = img.as_ref().map(|b| base64::engine::general_purpose::STANDARD.encode(b));
            if self.send(json!({"cmd": "show_icon", "key": k, "data": data})).is_none() {
                return;
            }
            let _ = app.emit("oled_live", json!({"key": k, "data": data}));
            match img {
                Some(b) => sent.insert(k, b),
                None => sent.remove(&k),
            };
        }
    }

    /// OLED-Abgleich im Hintergrund anstoßen – nie mehrere gleichzeitig (siehe SyncGate).
    fn sync_oled_bg(self: &Arc<Self>, app: &AppHandle) {
        if !self.oled_sync.request() {
            return;
        }
        let (me, app) = (self.clone(), app.clone());
        thread::spawn(move || loop {
            me.sync_oled(&app);
            if !me.oled_sync.next() {
                break;
            }
        });
    }

    /// Schickt jedem Display das passende Icon (set_icon) oder löscht es (clear_icon), wenn das gespeicherte
    /// Bild nicht zur aktuellen Belegung passt – so erscheint an einem anderen Board nie ein falsches Icon.
    /// Blockiert bis zu einige Sekunden: nur aus Hintergrund-Threads aufrufen.
    fn sync_oled(&self, app: &AppHandle) {
        let plan = {
            let s = self.state.lock().unwrap();
            let Some(config) = s.config.as_ref() else { return };
            if s.connection != "connected" || s.displays.is_empty() {
                return;
            }
            self.oled.lock().unwrap().plan(&s.displays, config, &s.actions)
        };
        for (key, data) in plan {
            let msg = match data {
                Some(d) => json!({"cmd": "set_icon", "key": key, "data": d}),
                None => json!({"cmd": "clear_icon", "key": key}),
            };
            let Some(rx) = self.send(msg) else { return };
            self.live_sent.lock().unwrap().remove(&key); // set_icon/clear_icon zeigt das gespeicherte Bild – Live neu schicken
            if let Ok(Err(BoardError::Board(e))) = rx.recv_timeout(Duration::from_secs(2))
                && e == "update_mode"
                && !std::mem::replace(&mut self.state.lock().unwrap().update_mode, true)
            {
                self.emit_state(app);
            }
        }
    }

    /// Anfrage schicken und auf die Antwort warten.
    fn request(&self, msg: Value, timeout: Duration) -> Result<Value, BoardError> {
        let rx = self.send_with(msg, timeout).ok_or_else(|| BoardError::Lost("nicht verbunden".into()))?;
        // etwas Luft: eine vorherige Anfrage in der Warteschlange kann noch laufen
        rx.recv_timeout(timeout + Duration::from_secs(2)).unwrap_or(Err(BoardError::Timeout))
    }

    /// Nach einem Neustart der Firmware (OLED-Plätze, Update): Zustand per hello auffrischen und Icons abgleichen.
    fn refresh_after_reload(self: &Arc<Self>, app: &AppHandle) {
        let (me, app) = (self.clone(), app.clone());
        thread::spawn(move || {
            for _ in 0..10 {
                thread::sleep(Duration::from_millis(1500));
                let port = me.state.lock().unwrap().port.clone().unwrap_or_default();
                if let Ok(v) = me.request(json!({"cmd": "hello"}), Duration::from_secs(1))
                    && let Ok(h) = board::parse_hello(&v, &port)
                {
                    me.set_connection(&app, "connected", Some(&h));
                    me.sync_oled_bg(&app);
                    return;
                }
            }
        });
    }

    /// Test-Modus ein/aus (Board tippt nichts, App startet nichts). Nur im RAM des Boards.
    pub fn set_test_mode(&self, app: &AppHandle, on: bool) -> Result<(), String> {
        match self.request(json!({"cmd": "set_test_mode", "on": on}), Duration::from_secs(2)) {
            Ok(_) => {
                self.state.lock().unwrap().test_mode = on;
                self.emit_state(app);
                Ok(())
            }
            Err(e) => Err(format!("Test-Modus nicht umgeschaltet: {e:?}")),
        }
    }

    pub fn set_oled_slots(self: &Arc<Self>, app: &AppHandle, slots: Vec<u8>) -> Result<(), String> {
        match self.request(json!({"cmd": "set_oled_slots", "slots": slots}), Duration::from_secs(3)) {
            Ok(_) => {
                self.refresh_after_reload(app);
                Ok(())
            }
            Err(BoardError::Board(e)) if e == "update_mode" => {
                Err("Board ist im Update-Modus – erst normal ab- und anstecken.".into())
            }
            Err(e) => Err(format!("OLED-Plätze nicht gesetzt: {e:?}")),
        }
    }

    /// Geht ein Update über den Datenkanal (v4, Normalbetrieb)?
    fn serial_update_possible(&self) -> bool {
        let s = self.state.lock().unwrap();
        s.connection == "connected" && s.proto.unwrap_or(0) >= 4 && !s.update_mode
    }

    /// Wohin ein Update ginge – die Oberfläche fragt beim Laufwerks-Weg mit Laufwerksbuchstaben nach.
    pub fn update_target(&self) -> Value {
        if self.serial_update_possible() {
            return json!({"kind": "serial"});
        }
        match fwupdate::find_circuitpy_drive() {
            Some(d) => json!({"kind": "drive", "drive": d, "macroboard": fwupdate::is_macroboard_drive(std::path::Path::new(&d))}),
            None => json!({"kind": "none"}),
        }
    }

    /// Firmware aktualisieren: über den Datenkanal (v4, Normalbetrieb) oder aufs Laufwerk (Update-Modus/alt).
    /// `drive` = das in der Oberfläche bestätigte Laufwerk; ohne Bestätigung wird nichts kopiert.
    pub fn update_firmware(self: &Arc<Self>, app: &AppHandle, dir: &std::path::Path, drive: Option<String>) -> Result<String, String> {
        let progress = |done: usize, total: usize| {
            let _ = app.emit("fw_progress", json!({"done": done, "total": total}));
        };
        if self.serial_update_possible() {
            // fehlt eine Datei, lieber gar nicht anfangen als eine halbe Firmware aufspielen
            let files = fwupdate::read_files(dir)?;
            let msgs = fwupdate::plan_upload(&files);
            let (commit, chunks) = msgs.split_last().expect("plan_upload endet immer mit commit_files");
            for (i, msg) in chunks.iter().enumerate() {
                progress(i, msgs.len());
                self.request(msg.clone(), Duration::from_secs(5))
                    .map_err(|e| format!("Update abgebrochen (nichts ersetzt): {e:?}"))?;
            }
            progress(chunks.len(), msgs.len());
            // Prüfen + Tauschen dauert auf dem Board einige Sekunden
            let done = self.request(commit.clone(), Duration::from_secs(15));
            progress(msgs.len(), msgs.len());
            return match done {
                Ok(_) => {
                    self.refresh_after_reload(app);
                    Ok(format!("{} Dateien übertragen – Board startet neu.", files.len()))
                }
                Err(BoardError::Board(e)) => Err(format!("Board hat das Update abgelehnt (alte Firmware bleibt): {e}")),
                Err(e) => {
                    // Antwort verpasst – der Tausch kann trotzdem geklappt haben; die LEDs sagen es
                    self.refresh_after_reload(app);
                    Ok(format!("Keine Bestätigung vom Board ({e:?}). Grüne LEDs nach dem Neustart = Update ok, rote = Fehler."))
                }
            };
        }
        let found = fwupdate::find_circuitpy_drive()
            .ok_or("Kein beschreibbares CIRCUITPY-Laufwerk. Board abstecken, Taste 1 halten und wieder einstecken.")?;
        if drive.as_deref() != Some(found.as_str()) {
            return Err(format!("Laufwerk {found} nicht bestätigt – nichts kopiert. Bitte erneut auf Aktualisieren klicken."));
        }
        let drive = found;
        let n = fwupdate::copy_to_drive(dir, &drive, &progress)?;
        Ok(format!("{n} Dateien nach {drive} kopiert. Jetzt Board ab- und wieder anstecken (ohne Taste 1), damit die neue Firmware im Normalbetrieb startet."))
    }

    pub fn rescan(&self) {
        self.rescan.store(true, Ordering::SeqCst);
    }

    /// Fehler melden – auch im Tray-Betrieb: im Zustand merken (Fenster zeigt ihn beim Öffnen) und im Tray-Tooltip.
    fn report_error(&self, app: &AppHandle, msg: String) {
        eprintln!("MacroBoard Fehler: {msg}");
        self.state.lock().unwrap().last_error = Some(msg.clone());
        if let Some(tray) = app.tray_by_id("tray") {
            let _ = tray.set_tooltip(Some(format!("MacroBoard – {msg}")));
        }
        let _ = app.emit("error", msg);
        self.emit_state(app);
    }

    pub fn clear_error(&self, app: &AppHandle) {
        self.state.lock().unwrap().last_error = None;
        if let Some(tray) = app.tray_by_id("tray") {
            let _ = tray.set_tooltip(Some("MacroBoard"));
        }
        self.emit_state(app);
    }

    /// Beim Beenden: offene Änderung sofort dauerhaft speichern (max. 1,5 s warten).
    pub fn flush(&self) {
        if self.autosave.lock().unwrap().flush() == Some(Out::Save)
            && let Some(rx) = self.send_config(true)
        {
            let _ = rx.recv_timeout(Duration::from_millis(1500));
        }
    }

    // --- Hintergrund ---

    pub fn start(self: &Arc<Self>, app: AppHandle) {
        let me = self.clone();
        let a = app.clone();
        thread::spawn(move || me.connection_loop(a));
        let me = self.clone();
        thread::spawn(move || me.timer_loop(app));
    }

    fn set_connection(&self, app: &AppHandle, connection: &str, hello: Option<&board::Hello>) {
        {
            let mut s = self.state.lock().unwrap();
            s.connection = connection.into();
            s.port = hello.map(|h| h.port.clone());
            s.fw = hello.map(|h| h.fw.clone());
            s.time_ms_at = hello.map(|h| (h.time_ms, unix_ms()));
            s.displays = hello.map(|h| h.displays.clone()).unwrap_or_default();
            s.update_mode = hello.is_some_and(|h| h.update_mode);
            s.test_mode = hello.is_some_and(|h| h.test_mode);
            s.oled_slots = hello.map(|h| h.oled_slots.clone()).unwrap_or_default();
            s.proto = hello.map(|h| h.proto);
        }
        *self.status_sent.lock().unwrap() = None; // Board hat nach Neustart/Trennen keinen Status mehr
        *self.sleep_sent.lock().unwrap() = None; // … und ist wach
        *self.profile_sent.lock().unwrap() = None; // … und kein Profil
        self.clear_live(app); // … und keine Live-Bilder
        self.emit_state(app);
    }

    fn connection_loop(self: &Arc<Self>, app: AppHandle) {
        let mut known: Vec<String> = Vec::new();
        loop {
            let ports: Vec<PortInfo> = serialport::available_ports()
                .unwrap_or_default()
                .into_iter()
                .map(|p| PortInfo {
                    vid: match &p.port_type {
                        serialport::SerialPortType::UsbPort(u) => Some(u.vid),
                        _ => None,
                    },
                    name: p.port_name,
                })
                .collect();
            let names: Vec<String> = ports.iter().map(|p| p.name.clone()).collect();
            let full = self.rescan.swap(false, Ordering::SeqCst) || board::needs_full_scan(&known, &names);
            known = names;
            for name in board::candidates(&ports, full) {
                let Ok(mut link) = board::SerialLink::open(&name) else { continue };
                match board::hello(&mut link, &name) {
                    Ok(h) => {
                        self.run_connected(&app, &mut link, h);
                        self.set_connection(&app, "lost", None);
                        break;
                    }
                    Err(BoardError::TooOld(_)) => {
                        let h = board::Hello { port: name.clone(), fw: "alt".into(), proto: 1, time_ms: 0, displays: vec![], update_mode: false, oled_slots: vec![], test_mode: false };
                        self.set_connection(&app, "too_old", Some(&h));
                        break;
                    }
                    Err(_) => continue,
                }
            }
            thread::sleep(RESCAN_EVERY);
        }
    }

    fn run_connected(self: &Arc<Self>, app: &AppHandle, link: &mut board::SerialLink, hello: board::Hello) {
        eprintln!("MacroBoard verbunden: {} {}", hello.port, hello.fw);
        let _ = board::drain(link); // liegengebliebene Antworten dürfen nicht als Antwort auf get_config gelten
        let (tx, rx) = mpsc::channel::<Request>();
        *self.requests.lock().unwrap() = Some(tx);
        self.set_connection(app, "connected", Some(&hello));

        // Erst die Config des Boards holen – außer es gibt eine ungespeicherte lokale Änderung,
        // dann gewinnt die lokale und geht als Vorschau raus.
        let dirty = self.state.lock().unwrap().dirty;
        if dirty {
            self.autosave.lock().unwrap().changed(self.now());
            self.sync_oled_bg(app); // Icons zur lokalen Belegung aufs (evtl. andere) Board bringen
        } else {
            let (me, app2) = (self.clone(), app.clone());
            // ponytail: Antwort kommt erst, wenn serve() läuft – kurzer Warte-Thread statt eigener Logik in serve().
            // Nur eine echte Config übernehmen, sonst bis zu 3× neu fragen; nie mit „nichts“ überschreiben.
            thread::spawn(move || {
                for _ in 0..3 {
                    let Some(reply) = me.send(json!({"cmd": "get_config"})) else { return };
                    if let Ok(Ok(r)) = reply.recv_timeout(Duration::from_secs(3))
                        && let Some(config) = board::config_from_reply(&r)
                    {
                        me.state.lock().unwrap().config = Some(config);
                        me.emit_state(&app2);
                        me.sync_oled_bg(&app2); // gespeicherte Icons aufs (evtl. andere) Board bringen
                        return;
                    }
                }
                me.report_error(&app2, "Belegung konnte nicht vom Board gelesen werden – Board bitte ab- und wieder anstecken".into());
            });
        }

        let err = board::serve(link, &rx, &mut |ev| self.on_event(app, ev));
        eprintln!("MacroBoard getrennt: {err:?}");
        *self.requests.lock().unwrap() = None;
    }

    fn on_event(self: &Arc<Self>, app: &AppHandle, ev: Event) {
        let (slot, kind) = match ev {
            Event::Key { key, down } => {
                *self.last_key.lock().unwrap() = Instant::now();
                let _ = app.emit("key", json!({"key": key, "down": down}));
                let s = self.state.lock().unwrap();
                if !down || s.proto.unwrap_or(0) >= 8 {
                    return; // ab v8 löst das Board die Geste auf und meldet sie per fire
                }
                let kind = s.config.as_ref().and_then(|c| c["keys"][key as usize]["type"].as_str()).unwrap_or("none");
                (key.to_string(), kind.to_string())
            }
            Event::Fire { id, kind } => {
                let _ = app.emit("fire", json!({"id": id, "type": kind}));
                (id, kind)
            }
        };
        let action = {
            let s = self.state.lock().unwrap();
            if kind != "host" || s.test_mode {
                return; // Test-Modus: die Oberfläche zeigt die Aktion nur an
            }
            s.active_map().1.keys.get(&slot).cloned()
        };
        let Some(action) = action else { return };
        let (me, app) = (self.clone(), app.clone());
        thread::spawn(move || me.run_action(&app, &slot, &action));
    }

    /// Ruhezustand prüfen (PC gesperrt / unbenutzt) und bei Änderung ans Board (ab v10) und an die Oberfläche.
    fn sync_sleep(&self, app: &AppHandle) {
        let locked = keymap::foreground().is_some_and(|(_, e)| e == "lockapp.exe");
        let idle = crate::sleep::system_idle_secs().min(self.last_key.lock().unwrap().elapsed().as_secs());
        let (want, send, changed) = {
            let mut s = self.state.lock().unwrap();
            let can = s.connection == "connected" && s.proto.unwrap_or(0) >= 10; // ältere Firmware kann nicht schlafen
            let want = can && crate::sleep::want_sleep(&s.prefs, locked, idle);
            let changed = s.asleep != want;
            s.asleep = want;
            (want, can, changed)
        };
        if changed {
            self.emit_state(app);
        }
        let mut sent = self.sleep_sent.lock().unwrap();
        if send && *sent != Some(want) && self.send(json!({"cmd": "set_sleep", "on": want})).is_some() {
            *sent = Some(want);
        }
    }

    pub fn set_sleep_prefs(&self, app: &AppHandle, prefs: crate::sleep::Prefs) -> Result<(), String> {
        crate::sleep::save(&self.prefs_path, &prefs)?;
        self.state.lock().unwrap().prefs = prefs;
        self.emit_state(app);
        self.sync_sleep(app);
        Ok(())
    }

    pub fn set_music_leds(&self, app: &AppHandle, on: bool) -> Result<(), String> {
        let old_prefs = self.snapshot().prefs;
        let mut prefs = old_prefs.clone();
        prefs.music_leds = on;
        crate::sleep::save(&self.prefs_path, &prefs)?;
        if let Err(error) = self.audio.set_music_capture(on) {
            let _ = crate::sleep::save(&self.prefs_path, &old_prefs);
            return Err(error);
        }
        self.state.lock().unwrap().prefs = prefs;
        self.now_playing.want(on || self.snapshot().oled_live.values().any(|w| *w == Widget::Song));
        self.status_sent.lock().unwrap().take();
        self.sync_status(app);
        self.emit_state(app);
        Ok(())
    }

    pub fn set_music_source(&self, app: &AppHandle, source: String) -> Result<(), String> {
        if !matches!(source.as_str(), "kick" | "bass" | "kick_bass" | "melody") { return Err("Unbekannte Musikquelle".into()); }
        let mut prefs = self.snapshot().prefs;
        prefs.music_source = source;
        crate::sleep::save(&self.prefs_path, &prefs)?;
        self.state.lock().unwrap().prefs = prefs;
        self.status_sent.lock().unwrap().take();
        self.sync_status(app);
        self.emit_state(app);
        Ok(())
    }

    pub fn set_music_auto_colors(&self, app: &AppHandle, on: bool) -> Result<(), String> {
        let mut prefs = self.snapshot().prefs;
        prefs.music_auto_colors = on;
        crate::sleep::save(&self.prefs_path, &prefs)?;
        self.state.lock().unwrap().prefs = prefs;
        self.status_sent.lock().unwrap().take();
        self.sync_status(app);
        self.emit_state(app);
        Ok(())
    }

    pub fn set_music_sensitivity(&self, app: &AppHandle, sensitivity: u8) -> Result<(), String> {
        if !(10..=100).contains(&sensitivity) { return Err("Empfindlichkeit muss zwischen 10 und 100 Prozent liegen".into()); }
        let mut prefs = self.snapshot().prefs;
        prefs.music_sensitivity = sensitivity;
        crate::sleep::save(&self.prefs_path, &prefs)?;
        self.state.lock().unwrap().prefs = prefs;
        self.status_sent.lock().unwrap().take();
        self.sync_status(app);
        self.emit_state(app);
        Ok(())
    }

    pub fn set_music_flash_color(&self, app: &AppHandle, color: [u8; 3]) -> Result<(), String> {
        let mut prefs = self.snapshot().prefs;
        prefs.music_flash_color = color;
        crate::sleep::save(&self.prefs_path, &prefs)?;
        self.state.lock().unwrap().prefs = prefs;
        self.status_sent.lock().unwrap().take();
        self.sync_status(app);
        self.emit_state(app);
        Ok(())
    }

    pub fn set_music_rest_color(&self, app: &AppHandle, color: [u8; 3]) -> Result<(), String> {
        let mut prefs = self.snapshot().prefs;
        prefs.music_rest_color = color;
        crate::sleep::save(&self.prefs_path, &prefs)?;
        self.state.lock().unwrap().prefs = prefs;
        self.status_sent.lock().unwrap().take();
        self.sync_status(app);
        self.emit_state(app);
        Ok(())
    }

    pub fn set_music_mixer(&self, app: &AppHandle, on: bool) -> Result<(), String> {
        let mut prefs = self.snapshot().prefs;
        prefs.music_mixer = on;
        crate::sleep::save(&self.prefs_path, &prefs)?;
        self.state.lock().unwrap().prefs = prefs;
        self.status_sent.lock().unwrap().take();
        self.sync_status(app);
        self.emit_state(app);
        Ok(())
    }



    /// Umschalt-Taste mit Tasten-Kombination: gemerkten Zustand umdrehen (auch per Knopf in der Oberfläche).
    pub fn flip_toggle(&self, app: &AppHandle, slot: &str) {
        {
            let mut s = self.state.lock().unwrap();
            let v = s.toggles.entry(slot.to_string()).or_insert(false);
            *v = !*v;
        }
        self.sync_status(app);
        self.emit_state(app);
    }

    fn run_action(&self, app: &AppHandle, slot: &str, action: &Action) {
        let label = |fallback: &str| if action.label.is_empty() { fallback.to_string() } else { action.label.clone() };
        let r = match action.kind.as_str() {
            "mic" => {
                let r = self.audio.toggle_mic().map(drop).map_err(|e| format!("Mikro: {e}"));
                self.sync_status(app); // Licht sofort, nicht erst beim nächsten Takt
                r
            }
            "sound" => self.toggle_sound(&action.target).map(drop).map_err(|e| format!("{}: {e}", label("Sound"))),
            "macro" => self.run_macro(&action.steps).map_err(|e| format!("{}: {e}", label("Makro"))),
            "text" => {
                let enter = if action.args == "enter" { "\n" } else { "" };
                macros::type_text(&format!("{}{enter}", action.target)).map_err(|e| format!("{}: {e}", label("Text")))
            }
            "toggle" if action.target == "mic" => {
                let r = self.audio.toggle_mic().map(drop).map_err(|e| format!("Mikro: {e}"));
                self.sync_status(app);
                r
            }
            "toggle" => {
                let r = self.run_macro(&action.steps).map_err(|e| format!("{}: {e}", label("Umschalten")));
                if r.is_ok() {
                    self.flip_toggle(app, slot);
                }
                r
            }
            "system" => actions::plan_system(&action.target).and_then(actions::run_system).map_err(|e| format!("{}: {e}", label("System"))),
            _ => actions::plan_launch(action).and_then(|l| actions::run(&l)).map_err(|e| format!("{}: {e}", label(&action.target))),
        };
        if let Err(e) = r {
            self.report_error(app, e);
        }
    }

    fn run_macro(&self, steps: &[macros::Step]) -> Result<(), String> {
        if self.state.lock().unwrap().proto.unwrap_or(0) < 8 {
            return Err("Makros brauchen Firmware 0.11 – unter ⚙ Einstellungen aktualisieren".into());
        }
        if self.macro_busy.swap(true, Ordering::SeqCst) {
            return Ok(()); // läuft schon
        }
        let tap = |codes: &[u8]| {
            self.request(json!({"cmd": "tap", "codes": codes}), Duration::from_secs(2))
                .map_err(|e| format!("Tasten nicht gesendet ({e:?})"))?;
            thread::sleep(Duration::from_millis(30)); // Windows verarbeitet die Tasten, bevor Text folgt
            Ok(())
        };
        let r = macros::run(steps, tap, macros::type_text, thread::sleep);
        self.macro_busy.store(false, Ordering::SeqCst);
        r
    }

    /// Status-Licht aus Belegung + Mikro/Lautsprecher-Zustand; bei Änderung an die Oberfläche und (ab v7) ans Board.
    fn sync_status(&self, app: &AppHandle) {
        let audio = self.audio.state();
        let (colors, changed, send) = {
            let mut s = self.state.lock().unwrap();
            let (map, actions) = s.active_map();
            self.now_playing.want(s.prefs.music_leds || s.oled_live.values().any(|w| *w == Widget::Song));
            let pattern_active = s.config.as_ref()
                .and_then(|c| c["leds"]["effect"].as_str()) == Some("custom");
            let status = status::status_colors(map, actions, audio, &s.toggles);
            let colors = if pattern_active {
                vec![None; 9]
            } else if s.prefs.music_leds {
                let bands = audio.music_bands;
                // Melody uses the mid band only; high frequencies often contain hi-hats and made it noisy.
                let (level, beat) = bands.map(|b| match s.prefs.music_source.as_str() {
                    "kick" => (b[0] * 1.8, audio.kick_beat * 1.5),
                    "kick_bass" => ((b[0] * 1.8).max(b[1] * 1.7), audio.kick_beat * 1.5),
                    "melody" => (b[2], audio.melody_beat),
                    _ => (b[1] * 1.7, audio.bass_beat * 1.5),
                }).unwrap_or((0.0, 0.0));
                let mixer_effect = s.prefs.music_mixer.then(|| mixer_effect_for(audio));
                s.music_mixer_effect = mixer_effect.map(str::to_owned);
                let mixer_section = s.prefs.music_mixer.then_some(audio.music_section);
                let leds = s.config.as_ref().map(|c| &c["leds"]);
                let use_rest_color = audio.kickroll_active
                    && matches!(s.prefs.music_source.as_str(), "kick" | "bass" | "kick_bass");
                let signal_active = bands.is_some_and(|b| b.iter().any(|v| *v > 0.002));
                let music = music_colors(Some(level), beat, leds, self.now_playing.get().as_ref(), self.now(), s.prefs.music_auto_colors, s.prefs.music_sensitivity, s.prefs.music_flash_color, s.prefs.music_rest_color, use_rest_color, signal_active, mixer_effect, mixer_section);
                // Status (Mikro stumm, Umschalt-Tasten) bleibt auch im Musikmodus sichtbar
                music.into_iter().zip(status).map(|(m, st)| st.or(m)).collect()
            } else {
                status
            };
            let changed = s.audio != audio || s.status_leds != colors;
            s.audio = audio;
            s.status_leds = colors.clone();
            (colors, changed, s.connection == "connected" && s.proto.unwrap_or(0) >= 7)
        };
        if changed {
            self.emit_state(app);
        }
        let mut sent = self.status_sent.lock().unwrap();
        if send && sent.as_ref() != Some(&colors) && self.send(json!({"cmd": "set_status", "colors": colors})).is_some() {
            *sent = Some(colors);
        }
    }

    fn timer_loop(&self, app: AppHandle) {
        for tick in 0u64.. {
            thread::sleep(TIMER_TICK);
            if tick % 6 == 0 {
                self.sync_profile(&app); // ~3× pro Sekunde reicht für einen Programmwechsel
            }
            if tick % 20 == 0 {
                self.sync_sleep(&app);
            }
            if tick % 20 == 0 {
                let mut c = self.cpu.lock().unwrap();
                c.1 = c.0.sample(); // Auslastung über die letzte Sekunde
            }
            if tick % 5 == 0 {
                self.sync_live(&app);
            }
            self.sync_status(&app);
            let outs = self.autosave.lock().unwrap().poll(self.now());
            for out in outs {
                match out {
                    Out::Preview => {
                        self.send_config(false);
                    }
                    Out::Save => {
                        let reply = match self.send_config(true) {
                            Some(rx) => rx.recv_timeout(Duration::from_secs(2)).unwrap_or(Err(BoardError::Timeout)),
                            None => Err(BoardError::Lost("nicht verbunden".into())),
                        };
                        match reply {
                            Ok(_) => {
                                let mut a = self.autosave.lock().unwrap();
                                a.saved();
                                if !a.is_dirty() {
                                    drop(a);
                                    self.state.lock().unwrap().dirty = false;
                                    self.emit_state(&app);
                                }
                            }
                            // Board lehnt die Config ab: melden, nicht endlos wiederholen (bleibt „ungespeichert“)
                            Err(BoardError::Board(msg)) => {
                                self.autosave.lock().unwrap().saved();
                                self.report_error(&app, format!("Board hat die Einstellungen abgelehnt: {msg}"));
                            }
                            // Timeout/getrennt: später erneut versuchen
                            Err(_) => self.autosave.lock().unwrap().save_failed(self.now()),
                        }
                    }
                }
            }
        }
    }
}

/// Combines the selected board effect with one selected audio source.
fn mixer_effect_for(audio: Audio) -> &'static str {
    let bands = audio.music_bands.unwrap_or([0.0; 4]);
    let low = bands[0] + bands[1];
    let mid = bands[2];
    let high = bands[3];
    if audio.kick_beat > 0.32 { return "comet"; }
    if audio.bass_beat > 0.32 { return "wave"; }
    if audio.melody_beat > 0.32 { return "plasma"; }
    match audio.music_section {
        0 if high > 0.006 => "twinkle",
        0 if low < 0.004 => "dim",
        0 => "breathe",
        2 if mid >= low * 0.55 => "plasma",
        2 => "rainbow",
        3 if high > mid => "twinkle",
        3 => "spectrum",
        _ if high > mid * 0.90 => "twinkle",
        _ if mid > low * 0.55 => "spectrum",
        _ if low > 0.004 => "wave",
        _ => "rainbow",
    }
}

fn music_colors(level: Option<f32>, beat: f32, leds: Option<&Value>, song: Option<&(String, String)>, elapsed_ms: u64, auto_colors: bool, sensitivity: u8, flash_color: [u8; 3], rest_color: [u8; 3], use_rest_color: bool, signal_active: bool, mixer_effect: Option<&str>, mixer_section: Option<u8>) -> Vec<Option<[u8; 3]>> {
    use std::hash::{Hash, Hasher};
    let Some(level) = level else { return vec![None; 9] };
    if !signal_active && beat < 0.02 { return vec![None; 9]; }
    let Some(leds) = leds else { return vec![None; 9] };
    let effect = mixer_effect.unwrap_or_else(|| leds["effect"].as_str().unwrap_or("rainbow"));
    if effect == "off" { return vec![None; 9]; }
    let speed = leds["speed"].as_f64().unwrap_or(5.0).clamp(1.0, 10.0) as f32;
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    song.map(|(title, artist)| { title.hash(&mut hash); artist.hash(&mut hash); });
    let song_hue = (hash.finish() % 360) as f32;
    let palette_hue = mixer_section.map(|section| match section {
        0 => 220.0, // ruhige Stellen: kühles Blau
        1 => 42.0,  // Beat: warmes Gold
        2 => 275.0, // Aufbau: Violett
        _ => 340.0, // Drop: kräftiges Pink/Rot
    }).unwrap_or(song_hue);
    let sensitivity = (sensitivity.clamp(10, 100) - 10) as f32 / 90.0;
    let threshold = 0.001 + (1.0 - sensitivity).powi(2) * 0.014;
    let response = ((level - threshold) / (0.04 - threshold).max(0.005)).clamp(0.0, 1.0);
    let energy = if use_rest_color {
        0.12 + response.sqrt() * 0.48
    } else {
        0.06 + response.sqrt() * 0.94
    };
    let beat = (beat * (0.5 + sensitivity * 4.0)).clamp(0.0, 1.0);
    (0..9).map(|i| {
        let user_color = leds["colors"][i].as_array().map(|c| [
            c.first().and_then(Value::as_u64).unwrap_or(255) as u8,
            c.get(1).and_then(Value::as_u64).unwrap_or(255) as u8,
            c.get(2).and_then(Value::as_u64).unwrap_or(255) as u8,
        ]).unwrap_or([255; 3]);
        let position = i as f32;
        let t = elapsed_ms as f32 / 1000.0;
        let mut cut_out = false;
        let (rgb, brightness) = match effect {
            "static" => (user_color, energy),
            "breathe" => {
                let breath = 0.35 + 0.65 * (0.5 + 0.5 * (t * speed * 1.8).sin());
                (user_color, energy * breath)
            }
            "dim" => (user_color, energy * 0.28),
            "twinkle" => {
                let sparkle = 0.25 + 0.75 * (0.5 + 0.5 * (t * speed * 2.0 + position * 1.7).sin());
                cut_out = sparkle < 0.32;
                (user_color, energy * sparkle)
            }
            "comet" => {
                let head = (elapsed_ms as f32 * speed / 180.0) % 9.0;
                let distance = (head - position).rem_euclid(9.0);
                let trail = (1.0 - distance / 4.5).max(0.0);
                cut_out = trail < 0.08;
                (hsv(palette_hue + position * 8.0, energy), trail)
            }
            "spectrum" => (hsv(palette_hue + t * speed * 48.0, energy), 1.0),
            "wave" => {
                let wave = 0.25 + 0.75 * (0.5 + 0.5 * (t * speed * 2.0 + position * 0.8).sin());
                (hsv(palette_hue + position * 28.0 + t * speed * 25.0, energy), wave)
            }
            "plasma" => {
                let plasma = 0.25 + 0.75 * (0.5 + 0.5 * (t * speed + position * 1.2).sin());
                (hsv(palette_hue + position * 24.0 + (t * speed + position).sin() * 38.0, energy), plasma)
            }
            _ => (hsv(palette_hue + position * 40.0 + t * speed * 20.0, energy), 1.0),
        };
        let rgb = if use_rest_color { rest_color } else if auto_colors {
            if matches!(effect, "static" | "breathe" | "dim" | "twinkle") {
                hsv(palette_hue + position * 18.0, 1.0)
            } else { rgb }
        } else { user_color };
        let mut color = if cut_out { [0.0; 3] } else { [
            (rgb[0] as f32 * brightness).clamp(0.0, 255.0),
            (rgb[1] as f32 * brightness).clamp(0.0, 255.0),
            (rgb[2] as f32 * brightness).clamp(0.0, 255.0),
        ] };
        // Beat highlight eases out with the detected bass/melody envelope instead of snapping off.
        for (i, channel) in color.iter_mut().enumerate() {
            *channel += (flash_color[i] as f32 - *channel) * beat;
        }
        Some([color[0] as u8, color[1] as u8, color[2] as u8])
    }).collect()
}

fn hsv(hue: f32, value: f32) -> [u8; 3] {
    let h = hue.rem_euclid(360.0) / 60.0;
    let c = 255.0 * value.clamp(0.0, 1.0);
    let x = c * (1.0 - (h.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match h as u8 {
        0 => (c, x, 0.0), 1 => (x, c, 0.0), 2 => (0.0, c, x),
        3 => (0.0, x, c), 4 => (x, 0.0, c), _ => (c, 0.0, x),
    };
    [r as u8, g as u8, b as u8]
}

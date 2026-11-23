//! Stummschaltung von Mikro und Lautsprecher (Windows Core Audio) – ein eigener Thread besitzt COM,
//! fragt alle 300 ms ab und schaltet auf Zuruf um. Das Standardgerät wird jedes Mal neu gesucht (Headset ab/an).
use crate::status::Audio;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const POLL: Duration = Duration::from_millis(300);

pub struct AudioMonitor {
    tx: Sender<Sender<Result<bool, String>>>,
    state: Arc<Mutex<Audio>>,
}

impl AudioMonitor {
    pub fn start() -> AudioMonitor {
        let (tx, rx) = channel::<Sender<Result<bool, String>>>();
        let state = Arc::new(Mutex::new(Audio::default()));
        let st = state.clone();
        std::thread::spawn(move || {
            imp::init();
            loop {
                let reply = match rx.recv_timeout(POLL) {
                    Ok(reply) => Some((reply, imp::toggle(true))),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return,
                };
                *st.lock().unwrap() = Audio { mic: imp::muted(true), speaker: imp::muted(false), volume: imp::level(false) };
                // erst nach dem Neulesen antworten – der Aufrufer zeigt das Licht dann sofort richtig
                if let Some((reply, r)) = reply {
                    let _ = reply.send(r);
                }
            }
        });
        AudioMonitor { tx, state }
    }

    /// Mikro stumm/an umschalten. Ok(true) = jetzt stumm.
    pub fn toggle_mic(&self) -> Result<bool, String> {
        let (reply, rx) = channel();
        self.tx.send(reply).map_err(|_| "Audio-Abfrage läuft nicht".to_string())?;
        rx.recv_timeout(Duration::from_secs(3)).unwrap_or(Err("Audio-Abfrage antwortet nicht".into()))
    }

    pub fn state(&self) -> Audio {
        *self.state.lock().unwrap()
    }
}

#[cfg(windows)]
mod imp {
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{eCapture, eCommunications, eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};

    pub fn init() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
    }

    /// Mikro = Standard-Kommunikationsgerät (nutzen Discord/Teams), Lautsprecher = Standard-Wiedergabegerät
    /// (darauf wirkt die Medientaste „Stumm“).
    fn volume(mic: bool) -> windows::core::Result<IAudioEndpointVolume> {
        unsafe {
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let dev = if mic { en.GetDefaultAudioEndpoint(eCapture, eCommunications)? } else { en.GetDefaultAudioEndpoint(eRender, eConsole)? };
            dev.Activate(CLSCTX_ALL, None)
        }
    }

    pub fn muted(mic: bool) -> Option<bool> {
        let v = volume(mic).ok()?;
        unsafe { v.GetMute().ok().map(|b| b.as_bool()) }
    }

    pub fn level(mic: bool) -> Option<f32> {
        let v = volume(mic).ok()?;
        unsafe { v.GetMasterVolumeLevelScalar().ok() }
    }

    pub fn toggle(mic: bool) -> Result<bool, String> {
        let v = volume(mic).map_err(|_| if mic { "Kein Mikrofon gefunden" } else { "Kein Wiedergabegerät gefunden" }.to_string())?;
        unsafe {
            let now = !v.GetMute().map_err(|e| e.to_string())?.as_bool();
            v.SetMute(now, std::ptr::null()).map_err(|e| e.to_string())?;
            Ok(now)
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn init() {}
    pub fn muted(_mic: bool) -> Option<bool> {
        None
    }
    pub fn level(_mic: bool) -> Option<f32> {
        None
    }
    pub fn toggle(_mic: bool) -> Result<bool, String> {
        Err("Nur unter Windows".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Echtes Gerät nötig, nur lesen – von Hand: cargo test --lib -- --ignored reads_real_mute_state
    #[test]
    #[ignore]
    fn reads_real_mute_state() {
        let m = AudioMonitor::start();
        std::thread::sleep(Duration::from_millis(700));
        let a = m.state();
        assert!(a.speaker.is_some(), "{a:?}");
        eprintln!("Zustand: {a:?}");
    }
}

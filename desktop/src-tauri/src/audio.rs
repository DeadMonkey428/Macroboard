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
    _music_stream: Mutex<Option<cpal::Stream>>,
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
                // Musikwerte schreibt der Loopback-Stream selbst – hier nur Mikro/Lautsprecher, ohne die Sperre zu halten
                let (mic, speaker, volume) = (imp::muted(true), imp::muted(false), imp::level(false));
                let mut state = st.lock().unwrap();
                (state.mic, state.speaker, state.volume) = (mic, speaker, volume);
                // erst nach dem Neulesen antworten – der Aufrufer zeigt das Licht dann sofort richtig
                if let Some((reply, r)) = reply {
                    let _ = reply.send(r);
                }
            }
        });
        AudioMonitor { tx, state, _music_stream: Mutex::new(None) }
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

    /// Loopback nur auf ausdrücklichen Wunsch starten; Ausschalten beendet den Stream sofort.
    pub fn set_music_capture(&self, on: bool) -> Result<(), String> {
        let mut stream = self._music_stream.lock().unwrap();
        if on && stream.is_none() {
            *stream = Some(imp::start_music_capture(self.state.clone()).ok_or("Windows-Audioanalyse konnte nicht gestartet werden")?);
        } else if !on {
            stream.take();
            let mut state = self.state.lock().unwrap();
            state.music_bands = None;
            state.kick_beat = 0.0;
            state.bass_beat = 0.0;
            state.melody_beat = 0.0;
            state.music_section = 0;
            state.kickroll_active = false;
        }
        Ok(())
    }
}

#[cfg(windows)]
mod imp {
    use super::Audio;
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};
    use std::time::Instant;
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::SampleFormat;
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

    pub fn start_music_capture(state: Arc<Mutex<Audio>>) -> Option<cpal::Stream> {
        let device = cpal::default_host().default_output_device()?;
        let supported = device.default_output_config().ok()?;
        let sample_format = supported.sample_format();
        let config = supported.config();
        let channels = usize::from(config.channels).max(1);
        let mut analyzer = SpectrumAnalyzer::new(config.sample_rate as f32);
        let callback = move |data: &cpal::Data, _: &cpal::InputCallbackInfo| {
            let samples: Option<Vec<f32>> = match sample_format {
                SampleFormat::F32 => data.as_slice::<f32>().map(|s| s.to_vec()),
                SampleFormat::I16 => data.as_slice::<i16>().map(|s| s.iter().map(|v| *v as f32 / 32768.0).collect()),
                SampleFormat::U16 => data.as_slice::<u16>().map(|s| s.iter().map(|v| (*v as f32 - 32768.0) / 32768.0).collect()),
                _ => None,
            };
            let Some(samples) = samples else { return };
            let mono: Vec<f32> = samples.chunks(channels).map(|frame| frame.iter().sum::<f32>() / frame.len() as f32).collect();
            if let Some((bands, kick_beat, bass_beat, melody_beat, music_section, kickroll_active)) = analyzer.push(&mono) {
                let mut current = state.lock().unwrap();
                current.music_bands = Some(bands);
                current.kick_beat = kick_beat;
                current.bass_beat = bass_beat;
                current.melody_beat = melody_beat;
                current.music_section = music_section;
                current.kickroll_active = kickroll_active;
            }
        };
        let stream = device.build_input_stream_raw(config, sample_format, callback, |err| eprintln!("Audio loopback: {err}"), None).ok()?;
        stream.play().ok()?;
        Some(stream)
    }

    pub fn toggle(mic: bool) -> Result<bool, String> {
        let v = volume(mic).map_err(|_| if mic { "Kein Mikrofon gefunden" } else { "Kein Wiedergabegerät gefunden" }.to_string())?;
        unsafe {
            let now = !v.GetMute().map_err(|e| e.to_string())?.as_bool();
            v.SetMute(now, std::ptr::null()).map_err(|e| e.to_string())?;
            Ok(now)
        }
    }

    struct SpectrumAnalyzer {
        sample_rate: f32,
        /// Hann-Fenster für 1024 Werte, einmal berechnet (vorher je Wert und Frequenz ein cos)
        window: Vec<f32>,
        samples: VecDeque<f32>,
        smoothed: [f32; 4],
        averages: [f32; 3],
        last_onsets: [Instant; 3],
        pulse_started: [Option<Instant>; 3],
        pulse_durations: [f32; 3],
        onset_armed: [bool; 3],
        below_threshold_since: [Option<Instant>; 3],
        section_energy: f32,
        previous_section_energy: f32,
        section_baseline: f32,
        section: u8,
        section_since: Instant,
        drop_until: Option<Instant>,
        kickroll_until: Option<Instant>,
    }

    impl SpectrumAnalyzer {
        fn new(sample_rate: f32) -> Self {
            let now = Instant::now();
            Self {
                sample_rate,
                window: (0..1024).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / 1023.0).cos()).collect(),
                samples: VecDeque::with_capacity(2048),
                smoothed: [0.0; 4],
                averages: [0.0; 3],
                last_onsets: [now - std::time::Duration::from_secs(1); 3],
                pulse_started: [None; 3],
                pulse_durations: [0.15, 0.24, 0.16],
                onset_armed: [true; 3],
                below_threshold_since: [None; 3],
                section_energy: 0.0,
                previous_section_energy: 0.0,
                section_baseline: 0.0,
                section: 0,
                section_since: now,
                drop_until: None,
                kickroll_until: None,
            }
        }

        fn push(&mut self, input: &[f32]) -> Option<([f32; 4], f32, f32, f32, u8, bool)> {
            self.samples.extend(input.iter().copied());
            let mut latest = None;
            while self.samples.len() >= 1024 {
                let frame: Vec<f32> = self.samples.iter().zip(&self.window).map(|(s, w)| s * w).collect();
                for _ in 0..512 { self.samples.pop_front(); }
                let raw = [
                    band_level(&frame, self.sample_rate, &[35.0, 45.0, 55.0, 65.0, 75.0, 90.0, 110.0, 130.0]),
                    band_level(&frame, self.sample_rate, &[55.0, 70.0, 90.0, 115.0, 145.0, 180.0, 220.0]),
                    band_level(&frame, self.sample_rate, &[220.0, 280.0, 350.0, 440.0, 550.0, 700.0, 900.0, 1150.0, 1450.0, 1800.0, 2200.0]),
                    band_level(&frame, self.sample_rate, &[2300.0, 3000.0, 3900.0, 5100.0, 6700.0, 8500.0, 10500.0]),
                ];
                let now = Instant::now();
                for i in 0..4 {
                    let smoothing = if raw[i] > self.smoothed[i] { 0.34 } else { 0.055 };
                    self.smoothed[i] += (raw[i] - self.smoothed[i]) * smoothing;
                }
                let bands = self.smoothed;
                // Kick, full bass, and pitched midrange are detected independently.
                // Onsets use the unsmoothed low-frequency frame so short kick transients survive the envelope smoothing.
                let selected = [raw[0], raw[1], bands[2]];
                let mut pulses = [0.0; 3];
                for i in 0..3 {
                    let (ratio, floor, cooldown_ms) = match i {
                        0 => (1.30, 0.004, 55),
                        1 => (1.24, 0.0045, 70),
                        _ => (1.22, 0.012, 145),
                    };
                    let threshold = (self.averages[i] * ratio).max(floor);
                    if selected[i] < threshold * 0.62 {
                        let since = self.below_threshold_since[i].get_or_insert(now);
                        if now.duration_since(*since).as_millis() >= 22 {
                            self.onset_armed[i] = true;
                        }
                    } else {
                        self.below_threshold_since[i] = None;
                    }
                    if self.onset_armed[i] && selected[i] > threshold
                        && now.duration_since(self.last_onsets[i]).as_millis() > cooldown_ms
                    {
                        let interval = now.duration_since(self.last_onsets[i]).as_secs_f32();
                        if i == 0 {
                            self.kickroll_until = if interval < 0.24 {
                                Some(now + std::time::Duration::from_millis(220))
                            } else { None };
                        }
                        let max_duration: f32 = match i { 0 => 0.24, 1 => 0.30, _ => 0.20 };
                        self.pulse_durations[i] = max_duration.min((interval * 0.70).max(0.07));
                        self.pulse_started[i] = Some(now);
                        self.last_onsets[i] = now;
                        self.onset_armed[i] = false;
                        self.below_threshold_since[i] = None;
                    }
                    let average_follow = match i { 0 => 0.045, 1 => 0.06, _ => 0.10 };
                    self.averages[i] = self.averages[i] * (1.0 - average_follow) + selected[i] * average_follow;
                    pulses[i] = self.pulse_started[i].map(|at| {
                        let elapsed = now.duration_since(at).as_secs_f32();
                        if i == 2 { (-elapsed / 0.16).exp() }
                        else { (1.0 - elapsed / self.pulse_durations[i]).clamp(0.0, 1.0).sqrt() }
                    }).unwrap_or(0.0);
                }
                let section_level = bands[1] + bands[2] * 0.75;
                self.previous_section_energy = self.section_energy;
                self.section_energy = self.section_energy * 0.82 + section_level * 0.18;
                self.section_baseline = self.section_baseline * 0.99 + self.section_energy * 0.01;
                if pulses[0] > 0.58 && self.section_energy > (self.section_baseline * 1.10).max(0.008) {
                    self.drop_until = Some(now + std::time::Duration::from_millis(420));
                }
                let next_section = if self.drop_until.is_some_and(|until| now < until) { 3 }
                    else if self.section_energy < 0.004 { 0 }
                    else if self.section_energy > self.section_baseline * 1.10
                        && self.section_energy - self.previous_section_energy > 0.0007 { 2 }
                    else { 1 };
                if next_section != self.section && now.duration_since(self.section_since).as_millis() >= 280 {
                    self.section = next_section;
                    self.section_since = now;
                }
                let kickroll_active = self.kickroll_until.is_some_and(|until| now < until);
                latest = Some((bands, pulses[0], pulses[1], pulses[2], self.section, kickroll_active));
            }
            latest
        }
    }

    fn band_level(samples: &[f32], rate: f32, frequencies: &[f32]) -> f32 {
        if samples.is_empty() || rate <= 0.0 { return 0.0; }
        let n = samples.len() as f32;
        let energy = frequencies.iter().filter(|f| **f < rate * 0.48).map(|frequency| {
            let coeff = 2.0 * (std::f32::consts::TAU * frequency / rate).cos();
            let (mut q1, mut q2) = (0.0, 0.0);
            for sample in samples {
                let q0 = coeff * q1 - q2 + sample;
                q2 = q1;
                q1 = q0;
            }
            (q1 * q1 + q2 * q2 - coeff * q1 * q2).max(0.0).sqrt() * 2.0 / n
        }).sum::<f32>() / frequencies.len() as f32;
        energy.clamp(0.0, 1.0)
    }

    #[cfg(test)]
    mod tests {
        use super::SpectrumAnalyzer;

        fn bands(freq: f32) -> [f32; 4] {
            let mut a = SpectrumAnalyzer::new(48000.0);
            let tone: Vec<f32> = (0..9600).map(|i| 0.5 * (std::f32::consts::TAU * freq * i as f32 / 48000.0).sin()).collect();
            a.push(&tone).unwrap().0
        }

        #[test]
        fn tiefer_ton_im_kick_band_hoher_in_der_melodie() {
            let low = bands(60.0);
            assert!(low[0] > 5.0 * low[2] && low[0] > 5.0 * low[3], "{low:?}");
            let mid = bands(440.0);
            assert!(mid[2] > 5.0 * mid[0] && mid[2] > 5.0 * mid[3], "{mid:?}");
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Audio;
    use std::sync::{Arc, Mutex};
    pub fn init() {}
    pub fn muted(_mic: bool) -> Option<bool> {
        None
    }
    pub fn level(_mic: bool) -> Option<f32> {
        None
    }
    pub fn start_music_capture(_state: Arc<Mutex<Audio>>) -> Option<cpal::Stream> { None }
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

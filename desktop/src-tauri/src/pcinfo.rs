//! Messwerte vom PC für Live-OLED: Ortszeit, CPU-Auslastung, laufender Song (Windows-Mediensteuerung).
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// (Stunde, Minute, Wochentag 0 = So, Tag, Monat) in Ortszeit.
#[cfg(windows)]
pub fn local_time() -> (u8, u8, u8, u8, u8) {
    // SAFETY: GetLocalTime füllt nur die übergebene Struktur.
    let t = unsafe {
        let mut t = std::mem::zeroed();
        windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t);
        t
    };
    let t: windows_sys::Win32::Foundation::SYSTEMTIME = t;
    (t.wHour as u8, t.wMinute as u8, t.wDayOfWeek as u8, t.wDay as u8, t.wMonth as u8)
}

#[cfg(not(windows))]
pub fn local_time() -> (u8, u8, u8, u8, u8) {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    (((s / 3600) % 24) as u8, ((s / 60) % 60) as u8, (((s / 86400) + 4) % 7) as u8, 1, 1) // ponytail: UTC, ohne Datum
}

/// CPU-Auslastung seit der letzten Messung (0–1); erste Messung = None.
#[derive(Default)]
pub struct CpuMeter(Option<(u64, u64)>); // (idle, gesamt) in 100 ns

impl CpuMeter {
    pub fn sample(&mut self) -> Option<f32> {
        let now = system_times()?;
        let prev = self.0.replace(now)?;
        usage(prev, now)
    }
}

/// Anteil nicht-idle zwischen zwei Messungen (idle, gesamt).
fn usage(prev: (u64, u64), now: (u64, u64)) -> Option<f32> {
    let total = now.1.checked_sub(prev.1).filter(|t| *t > 0)?;
    let idle = now.0.saturating_sub(prev.0).min(total);
    Some(1.0 - idle as f32 / total as f32)
}

#[cfg(windows)]
fn system_times() -> Option<(u64, u64)> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::GetSystemTimes;
    let z = || FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut idle, mut kernel, mut user) = (z(), z(), z());
    // SAFETY: drei gültige Zeiger auf lokale Strukturen.
    if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
        return None;
    }
    let v = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
    Some((v(idle), v(kernel) + v(user))) // Kernel-Zeit enthält die Idle-Zeit
}

#[cfg(not(windows))]
fn system_times() -> Option<(u64, u64)> {
    None
}

/// Laufender Song (Titel, Interpret), alle 2 s im eigenen Thread abgefragt – aber nur, solange eine Taste
/// das Song-Widget zeigt (`want`). Die Mediensteuerung kann blockieren; dann wartet nur dieser eine Thread.
#[derive(Clone, Default)]
pub struct NowPlaying {
    song: Arc<Mutex<Option<(String, String)>>>,
    wanted: Arc<AtomicBool>,
}

impl NowPlaying {
    pub fn start() -> Self {
        let me = NowPlaying::default();
        let (st, wanted) = (me.song.clone(), me.wanted.clone());
        std::thread::spawn(move || {
            #[cfg(windows)]
            // SAFETY: Thread-Apartment für WinRT, einmal für diesen Thread.
            unsafe {
                let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
            }
            let mut media = Media::default();
            loop {
                if wanted.load(Ordering::Relaxed) {
                    *st.lock().unwrap() = media.query();
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        });
        me
    }

    /// Abfragen nur, wenn ein Display den Song zeigt.
    pub fn want(&self, on: bool) {
        self.wanted.store(on, Ordering::Relaxed);
    }

    pub fn get(&self) -> Option<(String, String)> {
        self.song.lock().unwrap().clone()
    }
}

/// Ein Manager für die ganze Laufzeit. Früher entstand alle 2 s ein neuer – Windows hängt an jeden eigene
/// Hilfs-Threads, und reagiert eine Medien-App nicht, bleiben die für immer stehen (Tausende, über 1 GB).
#[cfg(windows)]
#[derive(Default)]
struct Media(Option<windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager>);

#[cfg(windows)]
impl Media {
    fn query(&mut self) -> Option<(String, String)> {
        use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as Manager;
        if self.0.is_none() {
            self.0 = Some(Manager::RequestAsync().ok()?.join().ok()?);
        }
        let session = self.0.as_ref()?.GetCurrentSession().ok()?;
        let props = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
        let title = props.Title().ok()?.to_string();
        (!title.is_empty()).then(|| (title, props.Artist().map(|a| a.to_string()).unwrap_or_default()))
    }
}

#[cfg(not(windows))]
#[derive(Default)]
struct Media;

#[cfg(not(windows))]
impl Media {
    fn query(&mut self) -> Option<(String, String)> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_from_deltas() {
        assert_eq!(usage((100, 1000), (150, 1100)), Some(0.5));
        assert_eq!(usage((100, 1000), (200, 1100)), Some(0.0));
        assert_eq!(usage((100, 1000), (100, 1000)), None); // keine Zeit vergangen
        assert_eq!(usage((100, 1000), (900, 1100)), Some(0.0)); // Unsinn wird begrenzt
    }

    #[test]
    #[ignore] // von Hand: Threads beim Abfragen zählen (Leck-Suche)
    fn now_playing_threads() {
        let mut media = Media::default();
        for i in 0..300 {
            let _ = media.query();
            if i % 50 == 0 {
                eprintln!("query {i}");
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        eprintln!("fertig, warte");
        std::thread::sleep(Duration::from_secs(25));
    }

    #[test]
    #[ignore] // von Hand: echte Werte
    fn reads_real_values() {
        let mut m = CpuMeter::default();
        m.sample();
        std::thread::sleep(Duration::from_millis(300));
        eprintln!("Zeit {:?} CPU {:?} Song {:?}", local_time(), m.sample(), Media::default().query());
    }
}

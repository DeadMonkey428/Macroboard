//! Messwerte vom PC für Live-OLED: Ortszeit, CPU-Auslastung, laufender Song (Windows-Mediensteuerung).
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

/// Laufender Song (Titel, Interpret), alle 2 s im eigenen Thread abgefragt – die Mediensteuerung kann blockieren.
#[derive(Clone, Default)]
pub struct NowPlaying(Arc<Mutex<Option<(String, String)>>>);

impl NowPlaying {
    pub fn start() -> Self {
        let me = NowPlaying::default();
        let st = me.0.clone();
        std::thread::spawn(move || loop {
            #[cfg(windows)]
            // SAFETY: Thread-Apartment für WinRT; mehrfach aufrufen ist harmlos.
            unsafe {
                let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
            }
            let song = query();
            *st.lock().unwrap() = song;
            std::thread::sleep(Duration::from_secs(2));
        });
        me
    }

    pub fn get(&self) -> Option<(String, String)> {
        self.0.lock().unwrap().clone()
    }
}

#[cfg(windows)]
fn query() -> Option<(String, String)> {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as Manager;
    let session = Manager::RequestAsync().ok()?.join().ok()?.GetCurrentSession().ok()?;
    let props = session.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
    let title = props.Title().ok()?.to_string();
    (!title.is_empty()).then(|| (title, props.Artist().map(|a| a.to_string()).unwrap_or_default()))
}

#[cfg(not(windows))]
fn query() -> Option<(String, String)> {
    None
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
    #[ignore] // von Hand: echte Werte
    fn reads_real_values() {
        let mut m = CpuMeter::default();
        m.sample();
        std::thread::sleep(Duration::from_millis(300));
        eprintln!("Zeit {:?} CPU {:?} Song {:?}", local_time(), m.sample(), query());
    }
}

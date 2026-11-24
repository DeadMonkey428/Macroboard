//! PC-Aktionen: actions.json laden/speichern und Ziele öffnen.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Action {
    /// open | sound | mic | macro | text | web | system | toggle
    pub kind: String,
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub args: String,
    #[serde(default)]
    pub label: String,
    /// Makro-Schritte; leer weggelassen, damit bestehende Tasten-„Gesichter“ (OLED) gleich bleiben
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<crate::macros::Step>,
    /// Umschalt-Taste (kind "toggle"): Zustand A und B
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub states: Vec<ToggleState>,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ToggleState {
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub color: [u8; 3],
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Actions {
    #[serde(default)]
    pub keys: BTreeMap<String, Action>, // Slot-ID: "0".."8", "3.hold", "L3.double" (keymap.rs)
}

/// `<pfad><suffix>`, z. B. actions.json → actions.json.bak
fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = OsString::from(path.as_os_str());
    s.push(suffix);
    s.into()
}

/// Fehlt → leer; kaputt → leer und Datei nach `<name>.bak` kopiert. Panikt nie.
pub fn load(path: &Path) -> Actions {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|_| {
            let _ = fs::copy(path, with_suffix(path, ".bak"));
            Actions::default()
        }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Actions::default(),
        Err(_) => {
            let _ = fs::copy(path, with_suffix(path, ".bak"));
            Actions::default()
        }
    }
}

pub fn save(path: &Path, a: &Actions) -> io::Result<()> {
    write_atomic(path, &serde_json::to_vec_pretty(a)?)
}

/// Atomar: `<name>.tmp` schreiben, dann über das Ziel umbenennen.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = with_suffix(path, ".tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)
}

/// Was gestartet wird – wie ein Doppelklick: Ziel, Parameter unverändert, Arbeitsverzeichnis = Ordner des Ziels.
#[derive(Clone, Debug, PartialEq)]
pub struct Launch {
    pub target: String,
    pub args: String,
    pub dir: Option<String>,
}

/// Leerzeichen trennen, doppelte Anführungszeichen klammern (kein Escape mit `\`). Nur außerhalb Windows nötig.
#[cfg(not(windows))]
fn split_args(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let (mut quoted, mut any) = (false, false);
    for c in s.chars() {
        match c {
            '"' => (quoted, any) = (!quoted, true),
            c if c.is_whitespace() && !quoted => {
                if any {
                    out.push(std::mem::take(&mut cur));
                    any = false;
                }
            }
            c => {
                cur.push(c);
                any = true;
            }
        }
    }
    if any {
        out.push(cur);
    }
    out
}

pub fn plan_launch(a: &Action) -> Result<Launch, String> {
    let target = a.target.trim();
    if target.is_empty() {
        return Err("Kein Ziel angegeben.".into());
    }
    if a.kind == "web" {
        let url = if target.contains("://") { target.to_string() } else { format!("https://{target}") };
        let quoted = format!("\"{}\"", url.replace('"', "%22"));
        // ponytail: Fenster/App-Fenster nur mit Edge (auf jedem Windows 11); Standardbrowser kann das nicht einheitlich
        return Ok(match a.args.as_str() {
            "window" => Launch { target: "msedge.exe".into(), args: format!("--new-window {quoted}"), dir: None },
            "app" => Launch { target: "msedge.exe".into(), args: format!("--app={quoted}"), dir: None },
            _ => Launch { target: url, args: String::new(), dir: None },
        });
    }
    // Nur echte Pfade (C:\… oder \\server\…) bekommen ein Arbeitsverzeichnis; URLs, ms-settings:, calc.exe nicht
    let is_path = target.starts_with(r"\\") || target.as_bytes().get(1..3) == Some(br":\".as_slice());
    let dir = if is_path && !target.contains("://") {
        Path::new(target).parent().map(|p| p.to_string_lossy().into_owned()).filter(|p| !p.is_empty())
    } else {
        None
    };
    Ok(Launch { target: target.into(), args: a.args.clone(), dir })
}

/// Wie ein Doppelklick im Explorer: eigenes Fenster, eigene Konsole für Konsolenprogramme.
/// (Command::spawn würde die Ein-/Ausgabe der App vererben – ein gestartetes python.exe lief dann
/// ohne Konsole in einer Fehlerschleife.)
#[cfg(windows)]
pub fn run(l: &Launch) -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (verb, file, params) = (w("open"), w(&l.target), w(&l.args));
    let dir = l.dir.as_deref().map(w);
    let dir_ptr = dir.as_ref().map_or(std::ptr::null(), |d| d.as_ptr());
    // SAFETY: alle Zeiger zeigen auf nullterminierte UTF-16-Puffer, die bis zum Ende des Aufrufs leben.
    let r = unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), file.as_ptr(), params.as_ptr(), dir_ptr, SW_SHOWNORMAL) };
    if r as isize > 32 {
        Ok(())
    } else {
        Err(format!("Konnte nicht geöffnet werden: {} (Fehlercode {})", l.target, r as isize))
    }
}

#[cfg(not(windows))]
pub fn run(l: &Launch) -> Result<(), String> {
    use std::process::{Command, Stdio};
    let t = &l.target;
    if l.args.is_empty() {
        return if t.contains("://") { tauri_plugin_opener::open_url(t, None::<&str>) } else { tauri_plugin_opener::open_path(t, None::<&str>) }
            .map_err(|e| format!("Konnte nicht geöffnet werden: {t} ({e})"));
    }
    let mut c = Command::new(t);
    c.args(split_args(&l.args)).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if let Some(d) = &l.dir {
        c.current_dir(d);
    }
    c.spawn().map(drop).map_err(|e| format!("Programm konnte nicht gestartet werden: {t} ({e})"))
}

/// System-Taste (kind "system"): was eine ID am PC auslöst.
#[derive(Debug, PartialEq)]
pub enum SystemAction {
    Launch(Launch),
    Lock,
    Sleep,
    ScreenOff,
}

pub fn plan_system(id: &str) -> Result<SystemAction, String> {
    let open = |t: &str| SystemAction::Launch(Launch { target: t.into(), args: String::new(), dir: None });
    Ok(match id {
        "lock" => SystemAction::Lock,
        "sleep" => SystemAction::Sleep,
        "screenoff" => SystemAction::ScreenOff,
        "taskmgr" => open("taskmgr.exe"),
        "desktop" => open("shell:::{3080F90D-D7AD-11D9-BD98-0000947B0257}"), // „Desktop anzeigen“ wie Win+D
        _ => return Err(format!("Unbekannte System-Aktion: {id}")),
    })
}

#[cfg(windows)]
pub fn run_system(a: SystemAction) -> Result<(), String> {
    use windows_sys::Win32::System::Power::SetSuspendState;
    use windows_sys::Win32::System::Shutdown::LockWorkStation;
    use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, HWND_BROADCAST, SC_MONITORPOWER, WM_SYSCOMMAND};
    // SAFETY: einfache Win32-Aufrufe ohne Zeiger
    let ok = unsafe {
        match a {
            SystemAction::Launch(l) => return run(&l),
            SystemAction::Lock => LockWorkStation() != 0,
            SystemAction::Sleep => SetSuspendState(false, false, false),
            SystemAction::ScreenOff => PostMessageW(HWND_BROADCAST, WM_SYSCOMMAND, SC_MONITORPOWER as usize, 2) != 0,
        }
    };
    if ok { Ok(()) } else { Err(format!("Windows hat abgelehnt ({})", io::Error::last_os_error())) }
}

#[cfg(not(windows))]
pub fn run_system(a: SystemAction) -> Result<(), String> {
    match a {
        SystemAction::Launch(l) => run(&l),
        _ => Err("Nur unter Windows".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mb-actions-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    fn act(target: &str, args: &str) -> Action {
        Action { kind: "open".into(), target: target.into(), args: args.into(), ..Default::default() }
    }

    #[test]
    fn load_missing_is_empty() {
        let d = tmp("missing");
        let a = load(&d.join("actions.json"));
        assert!(a.keys.is_empty());
        assert!(!d.exists());
    }

    #[test]
    fn load_corrupt_backs_up() {
        let d = tmp("corrupt");
        fs::create_dir_all(&d).unwrap();
        let p = d.join("actions.json");
        fs::write(&p, "{bad").unwrap();
        assert!(load(&p).keys.is_empty());
        assert_eq!(fs::read_to_string(d.join("actions.json.bak")).unwrap(), "{bad");
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn save_load_roundtrip() {
        let d = tmp("roundtrip");
        let p = d.join("sub").join("actions.json"); // Elternordner fehlt
        let mut a = Actions::default();
        a.keys.insert("6".into(), Action { label: "Discord".into(), ..act(r"C:\X\Discord.lnk", "") });
        save(&p, &a).unwrap();
        a.keys.insert("0".into(), act("https://example.com", ""));
        save(&p, &a).unwrap(); // überschreibt vorhandene Datei
        assert_eq!(load(&p), a);
        assert!(!p.with_file_name("actions.json.tmp").exists());
        // Form laut Spec: fehlende args/label sind erlaubt
        fs::write(&p, r#"{"keys":{"3":{"kind":"open","target":"x"}}}"#).unwrap();
        assert_eq!(load(&p).keys["3"], act("x", ""));
        fs::remove_dir_all(&d).unwrap();
    }

    fn launch(target: &str, args: &str, dir: Option<&str>) -> Launch {
        Launch { target: target.into(), args: args.into(), dir: dir.map(Into::into) }
    }

    #[test]
    fn plan_passes_args_verbatim_for_every_target() {
        // auch .bat/.lnk bekommen Parameter; nichts wird zerlegt oder neu zusammengesetzt
        let args = r#"--a "b c\" -x"#;
        for t in [r"C:\X\a.exe", r"C:\X\run.bat", r"C:\X\Discord.lnk", r"C:\Program Files\B.EXE"] {
            assert_eq!(plan_launch(&act(t, args)).unwrap().args, args, "{t}");
        }
    }

    #[test]
    fn plan_working_dir_is_folder_of_path_target() {
        assert_eq!(plan_launch(&act(r"C:\Tools\port\app.exe", "")).unwrap(), launch(r"C:\Tools\port\app.exe", "", Some(r"C:\Tools\port")));
        // Freigabe-Stamm behält den Backslash (wie C:\) – für Windows ein gültiges Arbeitsverzeichnis
        assert_eq!(plan_launch(&act(r"\\nas\share\x.bat", "")).unwrap().dir.as_deref(), Some(r"\\nas\share\"));
        assert_eq!(plan_launch(&act(r"C:\x.exe", "")).unwrap().dir.as_deref(), Some(r"C:\"));
        // URLs, Shell-Adressen und bloße Programmnamen: kein Arbeitsverzeichnis
        for t in ["https://example.com/setup.exe", "ms-settings:", "calc.exe", r"shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"] {
            assert_eq!(plan_launch(&act(t, "")).unwrap(), launch(t, "", None), "{t}");
        }
    }

    #[test]
    fn plan_empty_target_err() {
        assert!(plan_launch(&act("", "")).is_err());
        assert!(plan_launch(&act("   ", "")).is_err());
    }

    fn web(url: &str, mode: &str) -> Action {
        Action { kind: "web".into(), target: url.into(), args: mode.into(), ..Default::default() }
    }

    #[test]
    fn webseite_im_tab_neuen_fenster_oder_app_fenster() {
        assert_eq!(plan_launch(&web("https://github.com", "tab")).unwrap(), launch("https://github.com", "", None));
        assert_eq!(plan_launch(&web(" github.com ", "")).unwrap(), launch("https://github.com", "", None));
        assert_eq!(plan_launch(&web("github.com/a b", "window")).unwrap(), launch("msedge.exe", "--new-window \"https://github.com/a b\"", None));
        assert_eq!(plan_launch(&web("http://localhost:3000/?q=\"x\"", "app")).unwrap(), launch("msedge.exe", "--app=\"http://localhost:3000/?q=%22x%22\"", None));
        assert!(plan_launch(&web("  ", "tab")).is_err());
    }

    #[test]
    fn system_aktionen() {
        assert_eq!(plan_system("lock"), Ok(SystemAction::Lock));
        assert_eq!(plan_system("sleep"), Ok(SystemAction::Sleep));
        assert_eq!(plan_system("screenoff"), Ok(SystemAction::ScreenOff));
        assert_eq!(plan_system("taskmgr"), Ok(SystemAction::Launch(launch("taskmgr.exe", "", None))));
        assert_eq!(plan_system("desktop"), Ok(SystemAction::Launch(launch("shell:::{3080F90D-D7AD-11D9-BD98-0000947B0257}", "", None))));
        assert!(plan_system("shutdown").is_err());
    }
}

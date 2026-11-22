//! PC-Aktionen: actions.json laden/speichern und Ziele öffnen.
#![allow(dead_code)] // ponytail: Verdrahtung folgt in Task 6

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Action {
    pub kind: String,
    pub target: String,
    #[serde(default)]
    pub args: String,
    #[serde(default)]
    pub label: String,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Actions {
    #[serde(default)]
    pub keys: BTreeMap<String, Action>, // Schlüssel "0".."8"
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

/// Atomar: `<name>.tmp` schreiben, dann über das Ziel umbenennen.
pub fn save(path: &Path, a: &Actions) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = with_suffix(path, ".tmp");
    fs::write(&tmp, serde_json::to_vec_pretty(a)?)?;
    fs::rename(&tmp, path)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Launch {
    Exe { path: String, args: Vec<String> },
    Shell(String),
}

/// Leerzeichen trennen, doppelte Anführungszeichen klammern (kein Escape mit `\`).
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
    // URL zuerst: https://…/setup.exe soll der Browser öffnen
    if !target.contains("://") && target.to_ascii_lowercase().ends_with(".exe") {
        return Ok(Launch::Exe { path: target.into(), args: split_args(&a.args) });
    }
    Ok(Launch::Shell(target.into()))
}

pub fn run(l: &Launch) -> Result<(), String> {
    match l {
        Launch::Exe { path, args } => std::process::Command::new(path)
            .args(args)
            .spawn()
            .map(drop)
            .map_err(|e| format!("Programm konnte nicht gestartet werden: {path} ({e})")),
        Launch::Shell(t) if t.contains("://") => tauri_plugin_opener::open_url(t, None::<&str>)
            .map_err(|e| format!("Adresse konnte nicht geöffnet werden: {t} ({e})")),
        Launch::Shell(t) => tauri_plugin_opener::open_path(t, None::<&str>)
            .map_err(|e| format!("Konnte nicht geöffnet werden: {t} ({e})")),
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
        Action { kind: "open".into(), target: target.into(), args: args.into(), label: String::new() }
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

    #[test]
    fn plan_exe_with_args() {
        let l = plan_launch(&act(r"C:\X\a.exe", r#"--a "b c""#)).unwrap();
        assert_eq!(l, Launch::Exe { path: r"C:\X\a.exe".into(), args: vec!["--a".into(), "b c".into()] });
        let l = plan_launch(&act(r"C:\Program Files\B.EXE", "")).unwrap();
        assert_eq!(l, Launch::Exe { path: r"C:\Program Files\B.EXE".into(), args: vec![] });
    }

    #[test]
    fn plan_shell_for_lnk_url_folder() {
        for t in [r"C:\X\Discord.lnk", "https://example.com/setup.exe", r"C:\Users\X\Ordner", r"C:\X\doc.pdf"] {
            assert_eq!(plan_launch(&act(t, "")).unwrap(), Launch::Shell(t.into()), "{t}");
        }
    }

    #[test]
    fn plan_empty_target_err() {
        assert!(plan_launch(&act("", "")).is_err());
        assert!(plan_launch(&act("   ", "")).is_err());
    }
}

//! Firmware-Update aus der App (Protokoll v4): Dateien gehen in Stücken über den Datenkanal
//! (`write_file`), danach prüft und tauscht das Board sie in einem Schritt (`commit_files`).
//! Notfallweg: direkt aufs beschreibbare CIRCUITPY-Laufwerk kopieren (Update-Modus / alte Firmware).
use serde_json::{json, Value};

/// Firmware-Dateien, die per Datenkanal aktualisiert werden (lib/ ändert sich selten → nur beim Laufwerks-Weg).
pub const FILES: &[&str] = &[
    "boot.py", "main.py", "protocol.py", "engine.py", "leds.py", "icons_store.py", "files.py", "font5x8.bin",
];
pub const CHUNK: usize = 1024;

/// CRC-32 (IEEE, wie `binascii.crc32` in CircuitPython).
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// Version der mitgelieferten Firmware aus protocol.py lesen (`"fw": "circuitpython-0.5"`).
pub fn bundled_version(protocol_py: &str) -> Option<String> {
    let i = protocol_py.find("\"fw\":")?;
    let rest = &protocol_py[i + 5..];
    let start = rest.find('"')? + 1;
    let end = rest[start..].find('"')? + start;
    Some(rest[start..end].to_string())
}

/// Alle FILES lesen – fehlt eine, wird gar nichts übertragen (nie eine halbe Firmware).
pub fn read_files(dir: &std::path::Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    FILES
        .iter()
        .map(|f| std::fs::read(dir.join(f)).map(|d| (f.to_string(), d)).map_err(|e| format!("{f}: {e}")))
        .collect::<Result<_, _>>()
        .map_err(|e| format!("Mitgelieferte Firmware unvollständig – nichts übertragen ({e})."))
}

/// Alle Nachrichten für einen Upload: write_file-Stücke je Datei, zum Schluss commit_files.
pub fn plan_upload(files: &[(String, Vec<u8>)]) -> Vec<Value> {
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD;
    let mut msgs = Vec::new();
    for (path, data) in files {
        let chunks: Vec<&[u8]> = if data.is_empty() { vec![&[][..]] } else { data.chunks(CHUNK).collect() };
        let mut offset = 0;
        for c in chunks {
            msgs.push(json!({"cmd": "write_file", "path": path, "offset": offset, "data": b64.encode(c)}));
            offset += c.len();
        }
    }
    let list: Vec<Value> =
        files.iter().map(|(p, d)| json!({"path": p, "size": d.len(), "crc32": crc32(d)})).collect();
    msgs.push(json!({"cmd": "commit_files", "files": list}));
    msgs
}

/// Beschreibbares CIRCUITPY-Laufwerk finden (Board im Update-Modus oder mit alter Firmware).
/// Mehrere → None, damit nie das falsche Board überschrieben wird.
pub fn find_circuitpy_drive() -> Option<String> {
    let found: Vec<String> = ('D'..='Z')
        .map(|c| format!("{c}:\\"))
        .filter(|d| {
            std::fs::read_to_string(std::path::Path::new(d).join("boot_out.txt"))
                .is_ok_and(|s| s.contains("CircuitPython"))
        })
        .filter(|d| {
            let probe = std::path::Path::new(d).join(".macroboard_schreibtest");
            let ok = std::fs::write(&probe, b"x").is_ok();
            let _ = std::fs::remove_file(&probe);
            ok
        })
        .collect();
    if found.len() == 1 { found.into_iter().next() } else { None }
}

/// Liegt auf dem Laufwerk eine MacroBoard-Firmware (protocol.py)? Sonst ist es vermutlich ein fremdes Board.
pub fn is_macroboard_drive(drive: &std::path::Path) -> bool {
    std::fs::read_to_string(drive.join("protocol.py")).is_ok_and(|s| s.contains("\"macroboard\""))
}

/// Firmware-Dateien (FILES) und `lib/` aufs Laufwerk kopieren. Nie settings.toml oder Icons.
pub fn copy_to_drive(src: &std::path::Path, drive: &str, progress: &dyn Fn(usize, usize)) -> Result<usize, String> {
    let dst = std::path::Path::new(drive);
    read_files(src)?; // fehlt eine Datei, gar nicht erst anfangen (nie eine halbe Firmware)
    let mut jobs: Vec<std::path::PathBuf> = FILES.iter().map(|f| f.into()).filter(|f: &std::path::PathBuf| src.join(f).is_file()).collect();
    collect_files(src, std::path::Path::new("lib"), &mut jobs);
    for (i, rel) in jobs.iter().enumerate() {
        progress(i, jobs.len());
        if let Some(parent) = dst.join(rel).parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::copy(src.join(rel), dst.join(rel)).map_err(|e| format!("{}: {e}", rel.display()))?;
    }
    // Markierung zuletzt: die neue Firmware leuchtet beim ersten Normalstart grün und löscht sie
    std::fs::write(dst.join(".update_ok"), b"1").map_err(|e| format!(".update_ok: {e}"))?;
    progress(jobs.len(), jobs.len());
    Ok(jobs.len())
}

fn collect_files(root: &std::path::Path, rel: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(root.join(rel)) else { return };
    for e in entries.flatten() {
        let r = rel.join(e.file_name());
        if e.path().is_dir() {
            collect_files(root, &r, out);
        } else {
            out.push(r);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_macroboard_drive_only_by_its_protocol_file() {
        let dir = std::env::temp_dir().join(format!("mb_drive_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(!is_macroboard_drive(&dir)); // leeres/fremdes CircuitPython-Laufwerk
        std::fs::write(dir.join("protocol.py"), "HELLO = {\"device\": \"toaster\"}").unwrap();
        assert!(!is_macroboard_drive(&dir));
        std::fs::write(dir.join("protocol.py"), "HELLO = {\"ok\": True, \"device\": \"macroboard\"}").unwrap();
        let ok = is_macroboard_drive(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(ok);
    }

    #[test]
    fn copy_to_drive_refuses_incomplete_firmware() {
        let base = std::env::temp_dir().join(format!("mb_copy_{}", std::process::id()));
        let (src, dst) = (base.join("src"), base.join("dst"));
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&dst).unwrap();
        for f in FILES.iter().filter(|f| **f != "main.py") {
            std::fs::write(src.join(f), b"x").unwrap();
        }
        let r = copy_to_drive(&src, dst.to_str().unwrap(), &|_, _| {});
        let copied = std::fs::read_dir(&dst).unwrap().count();
        let _ = std::fs::remove_dir_all(&base);
        assert!(r.unwrap_err().contains("main.py"));
        assert_eq!(copied, 0, "nichts kopieren, wenn eine Datei fehlt");
    }

    #[test]
    fn read_files_refuses_incomplete_firmware() {
        let dir = std::env::temp_dir().join(format!("mb_fw_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for f in FILES {
            std::fs::write(dir.join(f), f.as_bytes()).unwrap();
        }
        assert_eq!(read_files(&dir).unwrap().len(), FILES.len());
        std::fs::remove_file(dir.join("leds.py")).unwrap();
        let err = read_files(&dir).unwrap_err();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(err.contains("leds.py"), "{err}");
    }

    #[test]
    fn copy_to_drive_copies_firmware_and_lib_but_never_settings() {
        let base = std::env::temp_dir().join(format!("mb-fw-{}", std::process::id()));
        let (src, dst) = (base.join("src"), base.join("drive"));
        std::fs::create_dir_all(src.join("lib/adafruit_hid")).unwrap();
        std::fs::create_dir_all(&dst).unwrap();
        for f in FILES {
            std::fs::write(src.join(f), "p").unwrap();
        }
        std::fs::write(src.join("main.py"), "neu").unwrap();
        std::fs::write(src.join("settings.toml"), "NICHT kopieren").unwrap();
        std::fs::write(src.join("lib/adafruit_hid/keyboard.mpy"), [1, 2, 3]).unwrap();
        std::fs::write(dst.join("settings.toml"), "MACROBOARD_OLEDS = \"1\"").unwrap();
        let n = copy_to_drive(&src, dst.to_str().unwrap(), &|_, _| {}).unwrap();
        assert_eq!(n, FILES.len() + 1);
        assert_eq!(std::fs::read_to_string(dst.join("main.py")).unwrap(), "neu");
        assert_eq!(std::fs::read(dst.join("lib/adafruit_hid/keyboard.mpy")).unwrap(), vec![1, 2, 3]);
        assert_eq!(std::fs::read_to_string(dst.join("settings.toml")).unwrap(), "MACROBOARD_OLEDS = \"1\"");
        // Markierung für „grün nach Update“ (neue Firmware löscht sie beim ersten Normalstart)
        assert!(dst.join(".update_ok").exists());
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn crc32_matches_standard_check_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn reads_bundled_version_from_protocol_py() {
        let src = "HELLO = {\"ok\": True, \"device\": \"macroboard\", \"proto\": 4, \"fw\": \"circuitpython-0.5\", \"keys\": 9}";
        assert_eq!(bundled_version(src).as_deref(), Some("circuitpython-0.5"));
        assert_eq!(bundled_version("nichts"), None);
    }

    #[test]
    fn plan_chunks_files_and_commits_with_crc() {
        let big = vec![7u8; CHUNK * 2 + 10];
        let msgs = plan_upload(&[("main.py".into(), big.clone()), ("leer.py".into(), vec![])]);
        let writes: Vec<_> = msgs.iter().filter(|m| m["cmd"] == "write_file").collect();
        assert_eq!(writes.len(), 4); // 3 Stücke + 1 leere Datei
        assert_eq!(
            writes.iter().map(|m| m["offset"].as_u64().unwrap()).collect::<Vec<_>>(),
            vec![0, CHUNK as u64, 2 * CHUNK as u64, 0]
        );
        let last = msgs.last().unwrap();
        assert_eq!(last["cmd"], "commit_files");
        assert_eq!(last["files"][0], json!({"path": "main.py", "size": big.len(), "crc32": crc32(&big)}));
        assert_eq!(last["files"][1]["size"], 0);
        // Base64 eines Stücks bleibt unter der Zeilengrenze von 2048 Bytes
        assert!(serde_json::to_string(writes[0]).unwrap().len() < 2048);
    }
}

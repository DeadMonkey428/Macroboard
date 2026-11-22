//! Programme (shell:AppsFolder inkl. Store-Apps, sonst Startmenü) auflisten und Programm-Icons als PNG holen.

use base64::Engine;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Program {
    pub name: String,
    pub path: String,
}

const FILTER: [&str; 5] = ["uninstall", "deinstall", "readme", "hilfe", "help"];
const ICON_SIZE: u32 = 48;

/// Benutzer- und Alle-Benutzer-Startmenü; fehlende Variablen/Ordner fallen einfach weg.
pub fn start_menu_roots() -> Vec<PathBuf> {
    ["APPDATA", "ProgramData"]
        .iter()
        .filter_map(std::env::var_os)
        .map(|d| PathBuf::from(d).join(r"Microsoft\Windows\Start Menu\Programs"))
        .collect()
}

/// Windows-Gesamtliste `shell:AppsFolder` (inkl. Store-Apps); scheitert sie, das Startmenü.
pub fn all_programs() -> Vec<Program> {
    match apps_folder() {
        Some(v) if !v.is_empty() => tidy(v),
        _ => list_programs(&start_menu_roots()),
    }
}

/// Alle `.lnk`/`.url` unter `roots` (rekursiv), aufgeräumt wie [`tidy`].
pub fn list_programs(roots: &[PathBuf]) -> Vec<Program> {
    let mut files = Vec::new();
    for r in roots {
        walk(r, &mut files);
    }
    tidy(
        files
            .into_iter()
            .filter_map(|p| {
                let ext = p.extension()?.to_str()?.to_ascii_lowercase();
                if ext != "lnk" && ext != "url" {
                    return None;
                }
                let name = p.file_stem()?.to_string_lossy().into_owned();
                Some(Program { name, path: p.to_string_lossy().into_owned() })
            })
            .collect(),
    )
}

/// Ohne Deinstallieren/Hilfe, je Name (Groß/klein egal) nur der erste, alphabetisch.
pub fn tidy(items: Vec<Program>) -> Vec<Program> {
    let mut seen = HashSet::new();
    let mut out: Vec<Program> = items
        .into_iter()
        .filter(|p| {
            let low = p.name.to_lowercase();
            !FILTER.iter().any(|w| low.contains(w)) && seen.insert(low)
        })
        .collect();
    out.sort_by_cached_key(|p| p.name.to_lowercase());
    out
}

#[cfg(windows)]
pub fn apps_folder() -> Option<Vec<Program>> {
    win::apps_folder()
}

#[cfg(not(windows))]
pub fn apps_folder() -> Option<Vec<Program>> {
    None
}

/// Symlink-Ordner werden nicht betreten (file_type folgt ihnen nicht) → keine Schleifen.
fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            walk(&p, out);
        } else {
            out.push(p);
        }
    }
}

// ponytail: Cache wächst unbegrenzt (wenige KB je Pfad, Startmenü = Hunderte); LRU erst wenn nötig.
static ICONS: LazyLock<Mutex<HashMap<String, Option<String>>>> = LazyLock::new(Default::default);

/// Icon als `data:image/png;base64,…`; Ergebnis (auch „keins“) im Speicher gemerkt.
pub fn icon_data_url(path: &str) -> Option<String> {
    if let Some(v) = ICONS.lock().unwrap().get(path) {
        return v.clone();
    }
    let v = icon_png(path, ICON_SIZE)
        .map(|png| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)));
    ICONS.lock().unwrap().insert(path.to_owned(), v.clone());
    v
}

/// Shell-Icon wie im Explorer (`.lnk` zeigt das Ziel-Icon, `shell:AppsFolder\…` das App-Icon) als PNG `size`×`size`.
#[cfg(windows)]
pub fn icon_png(path: &str, size: u32) -> Option<Vec<u8>> {
    let (w, h, rgba) = win::icon_rgba(path, size)?;
    encode(&scale(&rgba, w, h, size), size)
}

#[cfg(not(windows))]
pub fn icon_png(_path: &str, _size: u32) -> Option<Vec<u8>> {
    None
}

/// Bilinear auf vormultipliziertem Alpha (sonst dunkle Säume an transparenten Rändern).
#[cfg(windows)]
fn scale(src: &[u8], w: u32, h: u32, size: u32) -> Vec<u8> {
    let px = |x: u32, y: u32| {
        let i = ((y * w + x) * 4) as usize;
        let a = src[i + 3] as f32 / 255.0;
        [src[i] as f32 * a, src[i + 1] as f32 * a, src[i + 2] as f32 * a, src[i + 3] as f32]
    };
    let coord = |o: u32, n: u32| {
        let s = ((o as f32 + 0.5) * n as f32 / size as f32 - 0.5).clamp(0.0, (n - 1) as f32);
        let i = s.floor() as u32;
        (i, (i + 1).min(n - 1), s - i as f32)
    };
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        let (y0, y1, fy) = coord(y, h);
        for x in 0..size {
            let (x0, x1, fx) = coord(x, w);
            let (a, b, c, d) = (px(x0, y0), px(x1, y0), px(x0, y1), px(x1, y1));
            let v: [f32; 4] = std::array::from_fn(|k| {
                (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy
            });
            let al = v[3] / 255.0;
            let un = |c: f32| if al > 0.0 { (c / al).round().min(255.0) as u8 } else { 0 };
            out.extend([un(v[0]), un(v[1]), un(v[2]), v[3].round() as u8]);
        }
    }
    out
}

#[cfg(windows)]
fn encode(rgba: &[u8], size: u32) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, size, size);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    let mut wr = e.write_header().ok()?;
    wr.write_image_data(rgba).ok()?;
    wr.finish().ok()?;
    Some(out)
}

#[cfg(windows)]
mod win {
    use super::Program;
    use std::ptr::null_mut;
    use windows::Win32::Foundation::SIZE;
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{
        BHID_EnumItems, IEnumShellItems, IShellItem, IShellItemImageFactory, SHCreateItemFromParsingName, SIGDN,
        SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING, SIIGBF_ICONONLY,
    };
    use windows::core::{HSTRING, PWSTR};
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, GetObjectW, HBITMAP,
        HDC, ReleaseDC,
    };
    use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

    // Einmal je Thread; scheitert harmlos, wenn der Thread schon anders initialisiert ist. Kein CoUninitialize.
    thread_local!(static COM: () = {
        // SAFETY: reservierter Zeiger muss null sein.
        unsafe { CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) };
    });

    fn item(path: &str) -> Option<IShellItem> {
        COM.with(|_| ());
        // SAFETY: gültiger HSTRING, kein Bind-Kontext.
        unsafe { SHCreateItemFromParsingName(&HSTRING::from(path), None) }.ok()
    }

    fn name(it: &IShellItem, kind: SIGDN) -> Option<String> {
        // SAFETY: die Shell legt den String mit CoTaskMemAlloc an; wir geben ihn nach dem Kopieren frei.
        unsafe {
            let p: PWSTR = it.GetDisplayName(kind).ok()?;
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as _));
            s
        }
    }

    /// Alle Einträge von `shell:AppsFolder`; Ziel = `shell:AppsFolder\<AUMID>`.
    pub fn apps_folder() -> Option<Vec<Program>> {
        let folder = item("shell:AppsFolder")?;
        // SAFETY: COM-Aufrufe auf gültigen Schnittstellen.
        let en: IEnumShellItems = unsafe { folder.BindToHandler(None, &BHID_EnumItems) }.ok()?;
        let mut out = Vec::new();
        loop {
            let mut slot = [None];
            let mut n = 0;
            // Ende = S_FALSE, das `.ok()` als Erfolg meldet → auf die Anzahl schauen.
            if unsafe { en.Next(&mut slot, Some(&mut n)) }.is_err() || n == 0 {
                break;
            }
            let Some(it) = slot[0].take() else { break };
            if let (Some(name), Some(id)) = (name(&it, SIGDN_NORMALDISPLAY), name(&it, SIGDN_PARENTRELATIVEPARSING)) {
                out.push(Program { name, path: format!("shell:AppsFolder\\{id}") });
            }
        }
        Some(out)
    }

    /// (Breite, Höhe, RGBA) des Shell-Icons, wie der Explorer es zeigt.
    pub fn icon_rgba(path: &str, size: u32) -> Option<(u32, u32, Vec<u8>)> {
        let f: IShellItemImageFactory = windows::core::Interface::cast(&item(path)?).ok()?;
        let s = SIZE { cx: size as i32, cy: size as i32 };
        // SAFETY: die Bitmap gehört uns und wird unten freigegeben.
        let hbm = unsafe { f.GetImage(s, SIIGBF_ICONONLY) }.ok()?;
        let out = pixels(hbm.0);
        // SAFETY: s. o.
        unsafe { DeleteObject(hbm.0) };
        out
    }

    fn pixels(bmp: HBITMAP) -> Option<(u32, u32, Vec<u8>)> {
        let mut bm = BITMAP::default();
        // SAFETY: `bm` ist ein BITMAP der angegebenen Größe.
        if unsafe { GetObjectW(bmp, size_of::<BITMAP>() as i32, (&raw mut bm).cast()) } == 0 {
            return None;
        }
        let (w, h) = (bm.bmWidth, bm.bmHeight);
        if w <= 0 || h <= 0 {
            return None;
        }
        // SAFETY: Bildschirm-DC holen und unten wieder freigeben.
        let dc = unsafe { GetDC(null_mut()) };
        let px = bits(dc, bmp, w, h);
        // SAFETY: s. o.
        unsafe { ReleaseDC(null_mut(), dc) };
        let mut px = px?;
        // Gemessen: GetImage liefert hier gerades (nicht vormultipliziertes) Alpha, wie scale() es erwartet.
        let has_alpha = px.as_chunks::<4>().0.iter().any(|p| p[3] != 0);
        for p in px.as_chunks_mut::<4>().0 {
            p.swap(0, 2); // BGRA → RGBA
            if !has_alpha {
                p[3] = 255; // Bitmap ohne Alpha-Kanal: deckend
            }
        }
        Some((w as u32, h as u32, px))
    }

    /// Bitmap als 32-Bit-BGRA, Zeilen von oben nach unten.
    fn bits(dc: HDC, bmp: HBITMAP, w: i32, h: i32) -> Option<Vec<u8>> {
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut buf = vec![0u8; (w * h * 4) as usize];
        // SAFETY: `buf` fasst w*h 32-Bit-Pixel, `bi` beschreibt genau dieses Format.
        let n = unsafe { GetDIBits(dc, bmp, 0, h as u32, buf.as_mut_ptr().cast(), &mut bi, DIB_RGB_COLORS) };
        (n == h).then_some(buf)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mb-programs-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    fn touch(p: &Path) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, b"").unwrap();
    }

    #[test]
    fn lists_filters_dedupes_and_sorts() {
        let (a, b) = (tmp("a"), tmp("b"));
        touch(&a.join("zeta.lnk"));
        touch(&a.join("Tools/Sub/Alpha.LNK"));
        touch(&a.join("Tools/Web.url"));
        touch(&a.join("notes.txt"));
        touch(&a.join("Foo Uninstall.lnk"));
        touch(&a.join("Deinstallieren.lnk"));
        touch(&a.join("ReadMe.lnk"));
        touch(&a.join("Hilfe.lnk"));
        touch(&a.join("App Help.url"));
        touch(&b.join("ALPHA.lnk")); // doppelt (andere Schreibweise) → nur der erste
        touch(&b.join("beta.lnk"));
        let got = list_programs(&[a.clone(), b.clone(), tmp("fehlt")]);
        let names: Vec<_> = got.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Alpha", "beta", "Web", "zeta"]);
        assert_eq!(PathBuf::from(&got[0].path), a.join("Tools/Sub/Alpha.LNK"));
        assert_eq!(PathBuf::from(&got[1].path), b.join("beta.lnk"));
    }

    fn prog(name: &str, path: &str) -> Program {
        Program { name: name.into(), path: path.into() }
    }

    #[test]
    fn tidy_filters_dedupes_and_sorts() {
        let got = tidy(vec![
            prog("zeta", "z"),
            prog("Alpha", "a1"),
            prog("Foo Uninstall", "x"),
            prog("Deinstallieren", "x"),
            prog("ReadMe", "x"),
            prog("Hilfe", "x"),
            prog("App HELP", "x"),
            prog("ALPHA", "a2"), // doppelt (andere Schreibweise) → nur der erste
            prog("beta", "b"),
        ]);
        assert_eq!(got, [prog("Alpha", "a1"), prog("beta", "b"), prog("zeta", "z")]);
    }

    #[cfg(windows)]
    #[test]
    fn apps_folder_lists_shell_targets() {
        let t = std::time::Instant::now();
        let got = tidy(apps_folder().expect("AppsFolder"));
        eprintln!("{} Einträge in {:?}", got.len(), t.elapsed());
        for p in got.iter().filter(|p| p.path.contains('!')).take(5).chain(got.iter().take(3)) {
            eprintln!("  {} -> {}", p.name, p.path);
        }
        assert!(!got.is_empty());
        assert!(got.iter().any(|p| p.path.starts_with("shell:AppsFolder\\")));
    }

    #[cfg(windows)]
    #[test]
    fn store_app_icon_is_png() {
        let calc = "shell:AppsFolder\\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App";
        if !apps_folder().unwrap_or_default().iter().any(|p| p.path == calc) {
            eprintln!("Rechner nicht installiert – übersprungen");
            return;
        }
        let png = icon_png(calc, 48).expect("Icon");
        assert_eq!(&png[..4], &[137, 80, 78, 71]);
        let (w, h, rgba) = win::icon_rgba(calc, 48).unwrap();
        assert!(w > 0 && h > 0 && rgba.as_chunks::<4>().0.iter().any(|p| p[3] != 0), "nicht komplett durchsichtig");
    }

    #[cfg(windows)]
    #[test]
    fn notepad_icon_is_png() {
        let png = icon_png("C:\\Windows\\System32\\notepad.exe", 48).expect("Icon");
        assert_eq!(&png[..4], &[137, 80, 78, 71]);
    }

    #[test]
    fn missing_path_has_no_icon() {
        assert_eq!(icon_png("C:\\gibt\\es\\nicht.exe", 48), None);
    }
}

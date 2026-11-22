//! Startmenü-Programme auflisten und Programm-Icons als PNG holen.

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

/// Alle `.lnk`/`.url` unter `roots` (rekursiv), ohne Deinstallieren/Hilfe, je Name einmal, alphabetisch.
pub fn list_programs(roots: &[PathBuf]) -> Vec<Program> {
    let mut files = Vec::new();
    for r in roots {
        walk(r, &mut files);
    }
    let mut seen = HashSet::new();
    let mut out: Vec<Program> = files
        .into_iter()
        .filter_map(|p| {
            let ext = p.extension()?.to_str()?.to_ascii_lowercase();
            if ext != "lnk" && ext != "url" {
                return None;
            }
            let name = p.file_stem()?.to_string_lossy().into_owned();
            let low = name.to_lowercase();
            if FILTER.iter().any(|w| low.contains(w)) || !seen.insert(low) {
                return None;
            }
            Some(Program { name, path: p.to_string_lossy().into_owned() })
        })
        .collect();
    out.sort_by_cached_key(|p| p.name.to_lowercase());
    out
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

/// Shell-Icon wie im Explorer (`.lnk` zeigt das Ziel-Icon) als PNG `size`×`size`.
#[cfg(windows)]
pub fn icon_png(path: &str, size: u32) -> Option<Vec<u8>> {
    if !Path::new(path).exists() {
        return None;
    }
    let (w, h, rgba) = win::icon_rgba(path)?;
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
    use std::ptr::null_mut;
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, GetObjectW, HBITMAP,
        HDC, ReleaseDC,
    };
    use windows_sys::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    use windows_sys::Win32::UI::Shell::{SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGetFileInfoW};
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};

    // Einmal je Thread; scheitert harmlos, wenn der Thread schon anders initialisiert ist. Kein CoUninitialize.
    thread_local!(static COM: () = {
        // SAFETY: reservierter Zeiger muss null sein.
        unsafe { CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) };
    });

    /// (Breite, Höhe, RGBA) des großen Shell-Icons.
    pub fn icon_rgba(path: &str) -> Option<(u32, u32, Vec<u8>)> {
        COM.with(|_| ());
        let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
        let mut fi = SHFILEINFOW::default();
        // SAFETY: `wide` nullterminiert, `fi` gültig und groß genug.
        let r = unsafe {
            SHGetFileInfoW(wide.as_ptr(), 0, &mut fi, size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | SHGFI_LARGEICON)
        };
        if r == 0 || fi.hIcon.is_null() {
            return None;
        }
        let mut ii = ICONINFO::default();
        // SAFETY: hIcon gehört uns und wird hier freigegeben; GetIconInfo legt eigene Kopien der Bitmaps an.
        let ok = unsafe {
            let ok = GetIconInfo(fi.hIcon, &mut ii) != 0;
            DestroyIcon(fi.hIcon);
            ok
        };
        if !ok {
            return None;
        }
        let out = pixels(&ii);
        // SAFETY: die beiden Bitmaps aus GetIconInfo gehören uns.
        unsafe {
            if !ii.hbmColor.is_null() {
                DeleteObject(ii.hbmColor);
            }
            if !ii.hbmMask.is_null() {
                DeleteObject(ii.hbmMask);
            }
        }
        out
    }

    fn pixels(ii: &ICONINFO) -> Option<(u32, u32, Vec<u8>)> {
        if ii.hbmColor.is_null() {
            return None; // ponytail: einfarbige Icons (nur Maske) ausgelassen – im Startmenü praktisch nie
        }
        let mut bm = BITMAP::default();
        // SAFETY: `bm` ist ein BITMAP der angegebenen Größe.
        if unsafe { GetObjectW(ii.hbmColor, size_of::<BITMAP>() as i32, (&raw mut bm).cast()) } == 0 {
            return None;
        }
        let (w, h) = (bm.bmWidth, bm.bmHeight);
        if w <= 0 || h <= 0 {
            return None;
        }
        // SAFETY: Bildschirm-DC holen und unten wieder freigeben.
        let dc = unsafe { GetDC(null_mut()) };
        let color = bits(dc, ii.hbmColor, w, h);
        let mask = bits(dc, ii.hbmMask, w, h);
        // SAFETY: s. o.
        unsafe { ReleaseDC(null_mut(), dc) };
        let mut px = color?;
        // Altes Icon ohne Alpha-Kanal: Transparenz aus der Maske (weiß = durchsichtig).
        let has_alpha = px.as_chunks::<4>().0.iter().any(|p| p[3] != 0);
        for (i, p) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            p.swap(0, 2); // BGRA → RGBA
            if !has_alpha {
                p[3] = if mask.as_ref().is_some_and(|m| m[i * 4] != 0) { 0 } else { 255 };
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

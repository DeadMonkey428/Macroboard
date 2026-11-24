//! Live-OLED: Uhr, CPU, Lautstärke, Song und „Mikro stumm“ als 72×40-Bild im Board-Format
//! (5 Seiten × 72 Spalten, Bit 0 = oberste Zeile der Seite) – dieselbe 5×8-Schrift wie Firmware und Oberfläche.
use serde::{Deserialize, Serialize};

pub const W: usize = 72;
pub const H: usize = 40;
static FONT: &[u8] = include_bytes!("../../src/lib/font5x8.bin");

/// Was ein Display live zeigt (Einstellung je Taste).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Widget {
    Clock,
    Cpu,
    Volume,
    Song,
}

/// Messwerte vom PC für einen Durchlauf.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    /// (Stunde, Minute, Wochentag 0 = So, Tag, Monat)
    pub time: (u8, u8, u8, u8, u8),
    pub cpu: Option<f32>,
    pub volume: Option<f32>,
    pub speaker_muted: bool,
    /// (Titel, Interpret)
    pub song: Option<(String, String)>,
}

pub struct Canvas([bool; W * H]);

impl Canvas {
    pub fn new() -> Self {
        Canvas([false; W * H])
    }

    pub fn get(&self, x: usize, y: usize) -> bool {
        self.0[y * W + x]
    }

    fn set(&mut self, x: i32, y: i32) {
        if (0..W as i32).contains(&x) && (0..H as i32).contains(&y) {
            self.0[y as usize * W + x as usize] = true;
        }
    }

    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.set(xx, yy);
            }
        }
    }

    fn frame(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.rect(x, y, w, 1);
        self.rect(x, y + h - 1, w, 1);
        self.rect(x, y, 1, h);
        self.rect(x + w - 1, y, 1, h);
    }

    fn text(&mut self, t: &str, x: i32, y: i32, scale: i32) {
        for (i, c) in t.chars().enumerate() {
            let g = 2 + cp437(c) as usize * 5;
            for col in 0..5 {
                let bits = FONT.get(g + col).copied().unwrap_or(0);
                for row in 0..8 {
                    if bits >> row & 1 == 1 {
                        let px = x + (i as i32 * 6 + col as i32) * scale;
                        self.rect(px, y + row * scale, scale, scale);
                    }
                }
            }
        }
    }

    /// Waagrecht zentriert.
    fn center(&mut self, t: &str, y: i32, scale: i32) {
        self.text(t, (W as i32 - text_width(t, scale)) / 2, y, scale);
    }

    fn invert(&mut self) {
        self.0.iter_mut().for_each(|p| *p = !*p);
    }

    /// Board-Format: Seite p, Spalte x → Byte, Bit r = Zeile p*8+r.
    pub fn pages(&self) -> Vec<u8> {
        (0..H / 8)
            .flat_map(|p| (0..W).map(move |x| (0..8).fold(0u8, |b, r| b | (u8::from(self.get(x, p * 8 + r)) << r))))
            .collect()
    }
}

pub fn text_width(t: &str, scale: i32) -> i32 {
    let n = t.chars().count() as i32;
    if n == 0 { 0 } else { (n * 6 - 1) * scale }
}

/// Unicode → Position in der Schrift (Codepage 437, wie pixelfont.ts).
fn cp437(c: char) -> u8 {
    match c {
        'Ä' => 0x8e, 'Ö' => 0x99, 'Ü' => 0x9a, 'ä' => 0x84, 'ö' => 0x94, 'ü' => 0x81, 'ß' => 0xe1,
        'é' => 0x82, 'è' => 0x8a, 'à' => 0x85, '°' => 0xf8, '♪' => 0x0d,
        c if (c as u32) < 0x80 => c as u8,
        _ => b'?',
    }
}

/// Text auf höchstens `n` Zeilen zu je 12 Zeichen umbrechen (an Leerzeichen, sonst hart); Rest mit „…“-Ersatz „.“.
fn wrap(t: &str, n: usize) -> Vec<String> {
    wrap_first(t, n, 12)
}

/// Wie `wrap`, die erste Zeile hat aber nur `first` Zeichen Platz (z. B. neben dem ♪).
fn wrap_first(t: &str, n: usize, first: usize) -> Vec<String> {
    let mut lines: Vec<String> = vec![];
    let mut cur = String::new();
    for word in t.split_whitespace() {
        let mut word: Vec<char> = word.chars().collect();
        loop {
            let cols = if lines.is_empty() { first } else { 12 };
            let used = cur.chars().count();
            let room = if used == 0 { cols } else { cols.saturating_sub(used + 1) };
            if word.len() <= room {
                if used > 0 {
                    cur.push(' ');
                }
                cur.extend(word.iter());
                break;
            }
            if used > 0 {
                lines.push(std::mem::take(&mut cur));
                continue;
            }
            lines.push(word.drain(..cols).collect());
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    if lines.len() > n {
        lines.truncate(n);
        let cols = if n == 1 { first } else { 12 };
        let last = &mut lines[n - 1];
        let mut c: Vec<char> = last.chars().take(cols - 1).collect();
        c.push('.');
        *last = c.into_iter().collect();
    }
    lines
}

const DAYS: [&str; 7] = ["So", "Mo", "Di", "Mi", "Do", "Fr", "Sa"];

/// Bild für ein Widget.
pub fn render(w: Widget, i: &Info) -> Vec<u8> {
    let mut c = Canvas::new();
    match w {
        Widget::Clock => {
            let (h, m, wd, d, mo) = i.time;
            c.center(&format!("{h:02}:{m:02}"), 6, 2);
            c.center(&format!("{} {d}.{mo}.", DAYS[wd as usize % 7]), 28, 1);
        }
        Widget::Cpu => meter(&mut c, "CPU", i.cpu, false),
        Widget::Volume => meter(&mut c, "LAUT", i.volume, i.speaker_muted),
        Widget::Song => match &i.song {
            Some((title, artist)) => {
                c.text("♪", 0, 0, 1);
                let lines = wrap_first(title, 3, 10); // erste Zeile neben dem ♪: 10 Zeichen
                for (n, l) in lines.iter().enumerate() {
                    c.text(l, if n == 0 { 8 } else { 0 }, n as i32 * 9, 1);
                }
                if let Some(a) = wrap(artist, 1).first() {
                    c.rect(0, 30, W as i32, 1);
                    c.text(a, 0, 32, 1);
                }
            }
            None => {
                c.center("♪", 6, 2);
                c.center("keine Musik", 28, 1);
            }
        },
    }
    c.pages()
}

/// Großer Prozentwert mit Balken; `muted` = „STUMM“ statt Zahl.
fn meter(c: &mut Canvas, label: &str, v: Option<f32>, muted: bool) {
    c.center(label, 0, 1);
    let Some(v) = v else {
        c.center("--", 12, 2);
        return;
    };
    let pct = (v.clamp(0.0, 1.0) * 100.0).round() as i32;
    if muted {
        c.center("STUMM", 13, 2);
    } else {
        c.center(&format!("{pct}%"), 11, 3);
    }
    c.frame(0, 35, W as i32, 5);
    c.rect(1, 36, (W as i32 - 2) * pct / 100, 3);
}

/// Umschalt-Taste: Beschriftung des aktuellen Zustands, Zustand B weiß hinterlegt.
pub fn toggle_label(text: &str, on: bool) -> Vec<u8> {
    let mut c = Canvas::new();
    let t = text.trim();
    if t.chars().count() <= 6 {
        c.center(t, 13, 2);
    } else {
        let lines = wrap(t, 3);
        let top = (H as i32 - lines.len() as i32 * 11) / 2 + 1;
        for (n, l) in lines.iter().enumerate() {
            c.center(l, top + n as i32 * 11, 1);
        }
    }
    if on {
        c.invert();
    }
    c.pages()
}

/// Mikro-Taste, solange stumm: weiß hinterlegt, gut sichtbar.
pub fn mic_muted() -> Vec<u8> {
    let mut c = Canvas::new();
    c.center("MIKRO", 6, 1);
    c.center("STUMM", 18, 2);
    c.invert();
    c.pages()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit(pages: &[u8]) -> usize {
        pages.iter().map(|b| b.count_ones() as usize).sum()
    }

    #[test]
    fn pages_follow_board_format() {
        let mut c = Canvas::new();
        c.set(0, 0);
        c.set(71, 9); // Seite 1, Bit 1
        c.set(5, 39); // Seite 4, Bit 7
        let p = c.pages();
        assert_eq!(p.len(), 360);
        assert_eq!((p[0], p[72 + 71], p[4 * 72 + 5]), (1, 2, 128));
        assert_eq!(lit(&p), 3);
    }

    #[test]
    fn text_uses_font_and_clips() {
        let mut c = Canvas::new();
        c.text("I", 0, 0, 1);
        assert!(lit(&c.pages()) > 3);
        c.text("WWWWWWWWWWWWWWWWWWWW", 60, 35, 3); // ragt hinaus – kein Absturz
        assert_eq!(text_width("12:34", 2), 58);
        assert_eq!(text_width("", 2), 0);
    }

    #[test]
    fn every_widget_draws_something_and_changes_with_data() {
        let info = Info { time: (9, 5, 1, 23, 11), cpu: Some(0.42), volume: Some(0.3), speaker_muted: false, song: Some(("Bohemian Rhapsody".into(), "Queen".into())) };
        for w in [Widget::Clock, Widget::Cpu, Widget::Volume, Widget::Song] {
            let a = render(w, &info);
            assert_eq!(a.len(), 360);
            assert!(lit(&a) > 20, "{w:?}");
            assert_ne!(a, render(w, &Info::default()), "{w:?}");
        }
        assert_ne!(render(Widget::Volume, &info), render(Widget::Volume, &Info { speaker_muted: true, ..info.clone() }));
        assert_eq!(render(Widget::Cpu, &info), render(Widget::Cpu, &Info { cpu: Some(0.4201), ..info }));
    }

    #[test]
    fn song_first_line_fits_next_to_the_note() {
        let lines = wrap_first("Supercalifragilistic", 3, 10);
        assert_eq!(lines[0], "Supercalif");
        assert_eq!(lines[1], "ragilistic");
        assert!(text_width(&lines[0], 1) + 8 <= W as i32);
    }

    #[test]
    fn wrap_breaks_words_and_marks_cut() {
        assert_eq!(wrap("Bohemian Rhapsody", 3), vec!["Bohemian", "Rhapsody"]);
        assert_eq!(wrap("Supercalifragilistic", 3), vec!["Supercalifra", "gilistic"]);
        assert_eq!(wrap("a b c d e f g h i j k l m n o p q r s t u v w x y z", 2).len(), 2);
        assert!(wrap("one two three four five six seven", 1)[0].ends_with('.'));
        assert!(wrap("", 2).is_empty());
    }

    #[test]
    fn toggle_label_zeigt_text_und_kehrt_bei_b_um() {
        let a = toggle_label("Live", false);
        assert!(lit(&a) > 20 && lit(&a) < 360 * 8 / 4);
        assert_eq!(lit(&toggle_label("Live", true)), 360 * 8 - lit(&a));
        assert!(lit(&toggle_label("Aufnahme läuft gerade", false)) > 20); // lang: kleiner, umgebrochen
    }

    #[test]
    fn mic_muted_is_mostly_white() {
        assert!(lit(&mic_muted()) > 360 * 8 / 2);
    }
}

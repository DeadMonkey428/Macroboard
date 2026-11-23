//! Makros: Schritte nacheinander – Tasten über das Board (`tap`, so gehen auch Win-Kombis), Text als
//! Unicode-Eingabe am PC (unabhängig vom Tastaturlayout), Warten.
use serde::{Deserialize, Serialize};
use std::time::Duration;

pub const MAX_STEPS: usize = 50;
pub const MAX_WAIT_MS: u64 = 10_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    /// HID-Codes wie bei einer Kombination
    Keys(Vec<u8>),
    Text(String),
    Wait(u64),
}

/// Schritte ausführen; der erste Fehler bricht ab. Zu viele Schritte → Fehler, bevor etwas passiert.
pub fn run(
    steps: &[Step],
    tap: impl Fn(&[u8]) -> Result<(), String>,
    text: impl Fn(&str) -> Result<(), String>,
    sleep: impl Fn(Duration),
) -> Result<(), String> {
    if steps.len() > MAX_STEPS {
        return Err(format!("Makro hat mehr als {MAX_STEPS} Schritte"));
    }
    for s in steps {
        match s {
            Step::Keys(c) if c.is_empty() => {}
            Step::Keys(c) => tap(c)?,
            Step::Text(t) => text(t)?,
            Step::Wait(ms) => sleep(Duration::from_millis((*ms).min(MAX_WAIT_MS))),
        }
    }
    Ok(())
}

/// Text tippen wie eine Tastatur, Zeichen für Zeichen als Unicode; Zeilenumbruch = Enter.
#[cfg(windows)]
pub fn type_text(t: &str) -> Result<(), String> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, VK_RETURN,
    };
    let key = |vk: u16, scan: u16, flags: u32| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    };
    let mut inputs = Vec::new();
    for c in t.replace("\r\n", "\n").encode_utf16() {
        if c == u16::from(b'\n') {
            inputs.push(key(VK_RETURN, 0, 0));
            inputs.push(key(VK_RETURN, 0, KEYEVENTF_KEYUP));
        } else {
            inputs.push(key(0, c, KEYEVENTF_UNICODE));
            inputs.push(key(0, c, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP));
        }
    }
    if inputs.is_empty() {
        return Ok(());
    }
    // SAFETY: Zeiger und Länge stammen aus demselben Vec, die Struktur hat die von Windows erwartete Größe.
    let sent = unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32) };
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        Err("Text konnte nicht getippt werden (blockiert ein Programm mit Admin-Rechten die Eingabe?)".into())
    }
}

#[cfg(not(windows))]
pub fn type_text(_t: &str) -> Result<(), String> {
    Err("Nur unter Windows".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn exec(steps: &[Step], fail_tap: bool) -> (Result<(), String>, Vec<String>) {
        let log = RefCell::new(vec![]);
        let r = run(
            steps,
            |c| {
                log.borrow_mut().push(format!("tap {c:?}"));
                if fail_tap { Err("weg".into()) } else { Ok(()) }
            },
            |t| Ok(log.borrow_mut().push(format!("text {t}"))),
            |d| log.borrow_mut().push(format!("wait {}", d.as_millis())),
        );
        (r, log.into_inner())
    }

    #[test]
    fn runs_steps_in_order() {
        let steps = vec![Step::Keys(vec![224, 4]), Step::Wait(200), Step::Text("Grüezi 👋".into()), Step::Keys(vec![])];
        assert_eq!(exec(&steps, false), (Ok(()), vec!["tap [224, 4]".into(), "wait 200".into(), "text Grüezi 👋".into()]));
    }

    #[test]
    fn wait_is_capped_and_error_stops() {
        assert_eq!(exec(&[Step::Wait(999_999)], false).1, vec!["wait 10000"]);
        let (r, log) = exec(&[Step::Keys(vec![4]), Step::Text("nie".into())], true);
        assert!(r.is_err() && log == vec!["tap [4]"]);
    }

    #[test]
    fn too_many_steps_do_nothing() {
        let (r, log) = exec(&vec![Step::Wait(1); MAX_STEPS + 1], false);
        assert!(r.is_err() && log.is_empty());
    }

    #[test]
    fn json_form() {
        let steps: Vec<Step> = serde_json::from_str(r#"[{"keys":[4]},{"text":"a"},{"wait":5}]"#).unwrap();
        assert_eq!(steps, vec![Step::Keys(vec![4]), Step::Text("a".into()), Step::Wait(5)]);
        assert_eq!(serde_json::to_string(&steps).unwrap(), r#"[{"keys":[4]},{"text":"a"},{"wait":5}]"#);
    }
}

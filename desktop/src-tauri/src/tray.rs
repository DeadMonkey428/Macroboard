//! Tray-Menü: Status, Profil (automatisch oder fest), Sounds stoppen, Test-Modus, neu suchen, Fenster, Beenden.
use crate::app::State;
use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::{AppHandle, Wry};

/// Kurzform des Menü-Inhalts – das Menü wird nur neu gebaut, wenn sie sich ändert.
pub fn signature(s: &State) -> String {
    let profiles: Vec<_> = s.profiles.iter().map(|p| format!("{}={}", p.id, p.name)).collect();
    format!("{}|{:?}|{}|{:?}|{:?}|{:?}|{}", s.connection, s.port, s.test_mode, s.active_profile, s.profile_pin, s.proto, profiles.join(","))
}

pub fn build(app: &AppHandle, s: &State) -> tauri::Result<Menu<Wry>> {
    let connected = s.connection == "connected";
    let status = match s.connection.as_str() {
        "connected" => format!("verbunden · {}", s.port.as_deref().unwrap_or("")),
        "too_old" => "Firmware zu alt".into(),
        _ => "kein Board".into(),
    };
    let v8 = connected && s.proto.unwrap_or(0) >= 8;
    let active = s.profiles.iter().find(|p| s.active_profile.as_ref() == Some(&p.id)).map_or("Standard", |p| p.name.as_str());
    let pin = s.profile_pin.as_deref();

    let mut items: Vec<Box<dyn IsMenuItem<Wry>>> = vec![
        Box::new(MenuItem::with_id(app, "head", format!("MacroBoard – {status}"), false, None::<&str>)?),
        Box::new(PredefinedMenuItem::separator(app)?),
        Box::new(CheckMenuItem::with_id(app, "pin:auto", format!("Profil automatisch (jetzt: {active})"), v8, pin.is_none(), None::<&str>)?),
        Box::new(CheckMenuItem::with_id(app, "pin:", "Fest: Standard", v8, pin == Some(""), None::<&str>)?),
    ];
    for p in &s.profiles {
        let id = format!("pin:{}", p.id);
        items.push(Box::new(CheckMenuItem::with_id(app, id, format!("Fest: {}", p.name), v8, pin == Some(p.id.as_str()), None::<&str>)?));
    }
    items.push(Box::new(PredefinedMenuItem::separator(app)?));
    items.push(Box::new(MenuItem::with_id(app, "stop", "Alle Sounds stoppen", true, None::<&str>)?));
    items.push(Box::new(CheckMenuItem::with_id(app, "test", "Test-Modus", connected && s.proto.unwrap_or(0) >= 5, s.test_mode, None::<&str>)?));
    items.push(Box::new(MenuItem::with_id(app, "rescan", "Board neu suchen", true, None::<&str>)?));
    items.push(Box::new(PredefinedMenuItem::separator(app)?));
    items.push(Box::new(MenuItem::with_id(app, "open", "Fenster öffnen", true, None::<&str>)?));
    items.push(Box::new(MenuItem::with_id(app, "quit", "Beenden", true, None::<&str>)?));
    let refs: Vec<&dyn IsMenuItem<Wry>> = items.iter().map(|b| b.as_ref()).collect();
    Menu::with_items(app, &refs)
}

mod sounds;
mod status;
mod sleep;
mod tray;
mod audio;
mod actions;
mod app;
mod autosave;
mod backup;
mod board;
mod fwupdate;
mod keymap;
mod macros;
mod oled_live;
mod pcinfo;
mod oled;
mod programs;

use app::{Shared, State};
use serde_json::Value;
use std::sync::Arc;
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

type S<'a> = tauri::State<'a, Arc<Shared>>;

#[tauri::command]
fn get_state(shared: S) -> State {
    shared.state.lock().unwrap().clone()
}

#[tauri::command]
fn set_config(app: AppHandle, shared: S, config: Value) {
    shared.set_config(&app, config);
}

#[tauri::command]
fn set_action(app: AppHandle, shared: S, slot: String, action: Option<actions::Action>) -> Result<(), String> {
    shared.set_action(&app, slot, action)
}

#[tauri::command(async)]
fn export_backup(shared: S, path: String) -> Result<String, String> {
    shared.export_backup(std::path::Path::new(&path))
}

#[tauri::command(async)]
fn import_backup(app: AppHandle, shared: S, path: String) -> Result<String, String> {
    shared.inner().clone().import_backup(&app, std::path::Path::new(&path))
}

#[tauri::command]
fn live_images(shared: S) -> std::collections::BTreeMap<u8, String> {
    shared.live_images()
}

#[tauri::command]
fn set_sleep_prefs(app: AppHandle, shared: S, prefs: sleep::Prefs) -> Result<(), String> {
    shared.set_sleep_prefs(&app, prefs)
}

#[tauri::command]
fn set_music_leds(app: AppHandle, shared: S, on: bool) -> Result<(), String> {
    shared.set_music_leds(&app, on)
}

#[tauri::command]
fn set_music_source(app: AppHandle, shared: S, source: String) -> Result<(), String> {
    shared.set_music_source(&app, source)
}

#[tauri::command]
fn set_music_auto_colors(app: AppHandle, shared: S, on: bool) -> Result<(), String> {
    shared.set_music_auto_colors(&app, on)
}

#[tauri::command]
fn set_music_sensitivity(app: AppHandle, shared: S, sensitivity: u8) -> Result<(), String> {
    shared.set_music_sensitivity(&app, sensitivity)
}

#[tauri::command]
fn set_music_flash_color(app: AppHandle, shared: S, color: [u8; 3]) -> Result<(), String> {
    shared.set_music_flash_color(&app, color)
}

#[tauri::command]
fn set_music_rest_color(app: AppHandle, shared: S, color: [u8; 3]) -> Result<(), String> {
    shared.set_music_rest_color(&app, color)
}

#[tauri::command]
fn set_music_mixer(app: AppHandle, shared: S, on: bool) -> Result<(), String> {
    shared.set_music_mixer(&app, on)
}

#[tauri::command(async)]
fn list_ports() -> Vec<board::PortRow> {
    board::list_ports()
}

#[tauri::command]
fn set_profile_pin(app: AppHandle, shared: S, pin: Option<String>) {
    shared.set_profile_pin(&app, pin);
}

#[tauri::command]
fn flip_toggle(app: AppHandle, shared: S, slot: String) {
    shared.flip_toggle(&app, &slot);
}

#[tauri::command]
fn set_oled_live(app: AppHandle, shared: S, key: u8, widget: Option<oled_live::Widget>) {
    shared.set_oled_live(&app, key, widget);
}

#[tauri::command]
fn save_profile(app: AppHandle, shared: S, profile: keymap::Profile) -> Result<(), String> {
    shared.save_profile(&app, profile)
}

#[tauri::command]
fn delete_profile(app: AppHandle, shared: S, id: String) -> Result<(), String> {
    shared.delete_profile(&app, id)
}

#[tauri::command]
fn set_oled_custom(app: AppHandle, shared: S, key: u8, doc: Option<Value>, data: Option<String>) {
    shared.set_oled_custom(&app, key, doc.zip(data));
}

#[tauri::command(async)]
fn add_sounds(app: AppHandle, shared: S, paths: Vec<String>) -> Result<Vec<String>, String> {
    shared.add_sounds(&app, paths)
}

#[tauri::command]
fn remove_sound(app: AppHandle, shared: S, id: String) -> Result<(), String> {
    shared.remove_sound(&app, id)
}

#[tauri::command]
fn update_sound(app: AppHandle, shared: S, id: String, name: Option<String>, volume: Option<f32>) -> Result<(), String> {
    shared.update_sound(&app, id, name, volume)
}

#[tauri::command]
fn set_sound_master(app: AppHandle, shared: S, volume: f32) -> Result<(), String> {
    shared.set_sound_master(&app, volume)
}

#[tauri::command]
fn set_sound_mirror(app: AppHandle, shared: S, device: Option<String>) -> Result<(), String> {
    shared.set_sound_mirror(&app, device)
}

#[tauri::command(async)]
fn output_devices() -> Vec<String> {
    sounds::output_devices()
}

#[tauri::command(async)]
fn play_sound(shared: S, id: String) -> Result<bool, String> {
    shared.toggle_sound(&id)
}

#[tauri::command]
fn stop_sounds(shared: S) {
    shared.stop_sounds();
}

#[tauri::command(async)]
fn playing_sounds(shared: S) -> Vec<String> {
    shared.playing_sounds()
}

#[tauri::command(async)]
fn set_test_mode(app: AppHandle, shared: S, on: bool) -> Result<(), String> {
    shared.set_test_mode(&app, on)
}

#[tauri::command]
fn set_oled_slots(app: AppHandle, shared: S, slots: Vec<u8>) -> Result<(), String> {
    shared.set_oled_slots(&app, slots)
}

fn firmware_dir(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    app.path().resource_dir().map(|d| d.join("firmware")).map_err(|e| e.to_string())
}

/// Mitgelieferte Firmware-Version (aus der gebündelten protocol.py).
#[tauri::command]
fn bundled_firmware(app: AppHandle) -> Option<String> {
    let src = std::fs::read_to_string(firmware_dir(&app).ok()?.join("protocol.py")).ok()?;
    fwupdate::bundled_version(&src)
}

#[tauri::command(async)]
fn update_target(shared: S) -> Value {
    shared.update_target()
}

#[tauri::command(async)]
fn update_firmware(app: AppHandle, shared: S, drive: Option<String>) -> Result<String, String> {
    let dir = firmware_dir(&app)?;
    shared.inner().clone().update_firmware(&app, &dir, drive)
}

#[tauri::command]
fn set_oled_icon(app: AppHandle, shared: S, key: u8, entry: Value, action: Option<actions::Action>, data: String) {
    shared.set_oled_icon(&app, key, entry, action, data);
}

#[tauri::command]
fn clear_error(app: AppHandle, shared: S) {
    shared.clear_error(&app);
}

#[tauri::command]
fn rescan(shared: S) {
    shared.rescan();
}

#[tauri::command]
fn get_autostart(app: AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command]
fn set_autostart(app: AppHandle, on: bool) -> Result<(), String> {
    let m = app.autolaunch();
    if on { m.enable() } else { m.disable() }.map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn list_programs() -> Vec<programs::Program> {
    programs::all_programs()
}

/// Shell-Aufrufe können dauern → eigener Blocking-Thread statt Haupt-/Async-Thread.
#[tauri::command]
async fn get_icon(path: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || programs::icon_data_url(&path)).await.ok().flatten()
}

#[tauri::command]
fn quit(app: AppHandle) {
    quit_app(&app);
}

fn quit_app(app: &AppHandle) {
    app.state::<Arc<Shared>>().flush();
    app.exit(0);
}

/// Fenster zeigen; existiert es nicht (in den Tray geschlossen = zerstört), neu bauen.
fn open_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    let _ = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("MacroBoard")
        .inner_size(1280.0, 880.0)
        .min_inner_size(900.0, 600.0)
        .build();
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // zuerst: zweiter Start holt nur das Fenster der laufenden Instanz nach vorn
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| open_window(app)))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--hidden"])))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            get_state, set_config, set_action, save_profile, delete_profile, flip_toggle, list_ports, set_profile_pin, set_sleep_prefs, set_music_leds, set_music_source, set_music_auto_colors, set_music_sensitivity, set_music_flash_color, set_music_rest_color, set_music_mixer, set_oled_live, live_images, export_backup, import_backup, set_oled_icon, set_oled_custom, set_oled_slots, set_test_mode, add_sounds, remove_sound, update_sound, set_sound_master, set_sound_mirror, output_devices, play_sound, stop_sounds, playing_sounds, bundled_firmware, update_target, update_firmware, rescan, clear_error, get_autostart, set_autostart, list_programs, get_icon, quit
        ])
        .setup(|app| {
            let dir = app.path().app_config_dir()?;
            let shared = Shared::new(dir.join("actions.json"));
            shared.start(app.handle().clone());
            let menu = tray::build(app.handle(), &shared.snapshot())?;
            app.manage(shared);

            TrayIconBuilder::with_id("tray")
                .icon(app.default_window_icon().cloned().expect("App-Icon fehlt"))
                .tooltip("MacroBoard")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, e| {
                    let shared = app.state::<Arc<Shared>>();
                    match e.id.as_ref() {
                        "open" => open_window(app),
                        "quit" => quit_app(app),
                        "stop" => shared.stop_sounds(),
                        "rescan" => shared.rescan(),
                        "test" => {
                            let on = !shared.snapshot().test_mode;
                            let _ = shared.set_test_mode(app, on);
                        }
                        id if id.starts_with("pin:") => {
                            let pin = &id[4..];
                            shared.set_profile_pin(app, (pin != "auto").then(|| pin.to_string()));
                        }
                        _ => {}
                    }
                    // Häkchen sofort richtig, auch wenn sich am Zustand nichts geändert hat
                    shared.forget_tray();
                    shared.refresh_tray(app, &shared.snapshot());
                })
                .on_tray_icon_event(|tray, e| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                        open_window(tray.app_handle());
                    }
                })
                .build(app)?;

            if !std::env::args().any(|a| a == "--hidden") {
                open_window(app.handle());
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Fehler beim Start von MacroBoard")
        .run(|_app, event| {
            // Letztes Fenster zu → App bleibt im Tray. Nur app.exit(…) (Code gesetzt) beendet wirklich.
            if let RunEvent::ExitRequested { api, code: None, .. } = event {
                api.prevent_exit();
            }
        });
}

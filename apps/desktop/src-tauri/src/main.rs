//! The desktop app. Runs with the rights of the user; everything that needs more is done by the
//! helper, see crates/zerohub-helper.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod helper;
mod import;
mod probe;
mod services;
mod settings;
mod state;
mod tray;
mod window;

use std::sync::atomic::Ordering;
use std::time::Duration;

use tauri::{AppHandle, Manager, RunEvent, WindowEvent};
use zerohub_core::model::Request;

use state::AppState;

/// Given when the system starts the app at login.
const HIDDEN: &str = "--hidden";

fn main() {
    tauri::Builder::default()
        // First, so that a second start ends before it does anything.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| window::show_main(app)))
        .plugin(tauri_plugin_autostart::Builder::new().args([HIDDEN]).build())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            commands::snapshot,
            commands::change,
            commands::add_network,
            commands::import_profiles,
            commands::connect,
            commands::cancel_login,
            commands::remove_network,
            commands::copy_address,
            commands::copy_details,
            commands::set_up,
            commands::use_service,
            commands::update_service,
            commands::restart_helper,
            commands::open_console,
            commands::set_settings,
            commands::set_launch_at_login,
            commands::open_main,
            commands::quit,
            commands::resize_tray,
        ])
        .setup(|app| {
            let handle = app.handle();
            handle.state::<AppState>().set_settings(settings::load(handle));
            #[cfg(target_os = "macos")]
            menu(handle)?;
            tray::create(handle)?;
            window::create_main(handle)?;
            tray::update(handle, &handle.state::<AppState>().snapshot());
            state::watch(handle.clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event
                && window.label() == "main"
            {
                api.prevent_close();
                let app = window.app_handle().clone();
                // Networks go on in the background as long as there is a way back to the window.
                if cfg!(target_os = "macos") || app.state::<AppState>().snapshot().settings.tray {
                    let _ = window.hide();
                } else {
                    tauri::async_runtime::spawn(quit(app));
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("start ZeroHub")
        .run(|app, event| match event {
            RunEvent::ExitRequested { code: None, api, .. } => {
                api.prevent_exit();
                tauri::async_runtime::spawn(quit(app.clone()));
            }
            // The user logs out or the system shuts down.
            RunEvent::Exit => tauri::async_runtime::block_on(disconnect(app)),
            #[cfg(target_os = "macos")]
            RunEvent::Reopen { has_visible_windows: false, .. } => window::show_main(app),
            _ => {}
        });
}

/// Disconnects every network of ZeroHub once. The one in the NetBird app stays as it is.
async fn disconnect(app: &AppHandle) {
    if !app.state::<AppState>().quitting.swap(true, Ordering::SeqCst) {
        let _ = tokio::time::timeout(Duration::from_secs(15), helper::call(Request::DisconnectAll { installed: false })).await;
    }
}

pub async fn quit(app: AppHandle) {
    disconnect(&app).await;
    app.exit(0);
}

/// The system's own Quit item would end the app without disconnecting.
#[cfg(target_os = "macos")]
fn menu(app: &AppHandle) -> tauri::Result<()> {
    use tauri::menu::{MenuBuilder, MenuItemBuilder, SubmenuBuilder};
    let quit_item = MenuItemBuilder::with_id("quit", "Quit and disconnect").accelerator("Cmd+Q").build(app)?;
    let own = SubmenuBuilder::new(app, "ZeroHub").about(None).separator().hide().hide_others().show_all().separator().item(&quit_item).build()?;
    let edit = SubmenuBuilder::new(app, "Edit").undo().redo().separator().cut().copy().paste().select_all().build()?;
    let window = SubmenuBuilder::new(app, "Window").minimize().maximize().fullscreen().separator().close_window().build()?;
    app.set_menu(MenuBuilder::new(app).items(&[&own, &edit, &window]).build()?)?;
    app.on_menu_event(|app, event| {
        if event.id() == "quit" {
            tauri::async_runtime::spawn(quit(app.clone()));
        }
    });
    Ok(())
}

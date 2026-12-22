//! The main window and the native materials behind both windows.

use tauri::{AppHandle, Manager, Theme as NativeTheme, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::settings::{Material, Settings, Theme};
use crate::state::AppState;

/// Links in the web views never navigate them: only the bundled pages load.
pub fn is_own_page(url: &tauri::Url) -> bool {
    match url.scheme() {
        "tauri" => true,
        "http" | "https" if url.host_str() == Some("tauri.localhost") => true,
        "http" => cfg!(debug_assertions) && url.host_str() == Some("127.0.0.1") && url.port() == Some(5317),
        _ => false,
    }
}

pub fn create_main(app: &AppHandle) -> tauri::Result<()> {
    let builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
        .title("ZeroHub")
        .inner_size(1160.0, 760.0)
        .min_inner_size(480.0, 420.0)
        .center()
        .visible(false)
        .transparent(true)
        .accept_first_mouse(true)
        .on_navigation(is_own_page);
    #[cfg(target_os = "macos")]
    let builder = builder
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true)
        .traffic_light_position(tauri::LogicalPosition::new(24.0, 32.0));
    #[cfg(windows)]
    let builder = builder.decorations(false).shadow(true);
    builder.build()?;
    apply_look(app);
    Ok(())
}

pub fn show_main(app: &AppHandle) {
    if let Some(tray) = app.get_webview_window("tray") {
        let _ = tray.hide();
    }
    let Some(main) = app.get_webview_window("main") else { return };
    let _ = main.show();
    let _ = main.unminimize();
    let _ = main.set_focus();
}

/// Applies theme and material to both windows.
pub fn apply_look(app: &AppHandle) {
    let snapshot = app.state::<AppState>().snapshot();
    let settings = Settings {
        material: if snapshot.reduce_transparency { Material::Solid } else { snapshot.settings.material },
        ..snapshot.settings
    };
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        for (label, surface) in [("main", Surface::Window), ("tray", Surface::Tray)] {
            if let Some(window) = handle.get_webview_window(label) {
                let _ = window.set_theme(match settings.theme {
                    Theme::System => None,
                    Theme::Light => Some(NativeTheme::Light),
                    Theme::Dark => Some(NativeTheme::Dark),
                });
                if let Err(e) = apply_material(&window, surface, settings.material) {
                    eprintln!("window material: {e}");
                }
            }
        }
    });
}

#[derive(Clone, Copy, PartialEq)]
enum Surface {
    Window,
    Tray,
}

#[cfg(target_os = "macos")]
fn apply_material(window: &WebviewWindow, surface: Surface, material: Material) -> Result<(), window_vibrancy::Error> {
    use window_vibrancy::*;
    let radius = if surface == Surface::Window { 26.0 } else { 20.0 };
    let _ = clear_liquid_glass(window);
    let _ = clear_vibrancy(window);
    if material == Material::Solid {
        return Ok(());
    }
    // macOS 26 and later; earlier versions report that they do not have it.
    let glass = LiquidGlassOptions::new(NSGlassEffectViewStyle::Regular).radius(radius);
    apply_liquid_glass(window, glass).or_else(|_| {
        let effect = match surface {
            Surface::Window => NSVisualEffectMaterial::UnderWindowBackground,
            Surface::Tray => NSVisualEffectMaterial::Popover,
        };
        apply_vibrancy(window, effect, Some(NSVisualEffectState::Active), Some(radius))
    })
}

#[cfg(windows)]
fn apply_material(window: &WebviewWindow, surface: Surface, material: Material) -> Result<(), window_vibrancy::Error> {
    use window_vibrancy::*;
    let _ = clear_mica(window);
    let _ = clear_acrylic(window);
    match (material, surface) {
        (Material::Solid, _) => Ok(()),
        // Mica needs Windows 11.
        (_, Surface::Window) => apply_mica(window, None).or_else(|_| apply_acrylic(window, None)),
        (_, Surface::Tray) => apply_acrylic(window, None),
    }
}

#[cfg(target_os = "macos")]
pub fn reduce_transparency() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceTransparency()
}

#[cfg(windows)]
pub fn reduce_transparency() -> bool {
    personalize("EnableTransparency") == Some(0)
}

/// A value of the user's color settings.
#[cfg(windows)]
pub fn personalize(name: &str) -> Option<u32> {
    let user = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    user.open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").ok()?.get_value(name).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_bundled_pages_load() {
        let own = |s: &str| is_own_page(&s.parse().unwrap());
        assert!(own("tauri://localhost/index.html"));
        assert!(own("http://tauri.localhost/"));
        for bad in ["https://example.com", "http://127.0.0.1:8080", "file:///etc/passwd", "https://tauri.localhost.example.com"] {
            assert!(!own(bad), "{bad}");
        }
    }
}

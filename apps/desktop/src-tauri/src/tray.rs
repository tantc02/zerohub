//! The icon in the menu bar or system tray, and the panel it opens.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use tauri::image::Image;
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, PhysicalPosition, Rect, WebviewUrl, WebviewWindowBuilder, WindowEvent, include_image};
use zerohub_core::model::State as NetworkState;

use crate::state::{HelperStatus, Snapshot};
use crate::window::is_own_page;

const ID: &str = "zerohub";
const WIDTH: f64 = 348.0;
/// Between the icon and the panel.
const GAP: f64 = if cfg!(windows) { 12.0 } else { 6.0 };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    On,
    /// All networks are off.
    Off,
    /// A login expired, a network failed or the helper stopped.
    Attention,
}

#[derive(Default)]
pub struct Panel {
    /// Where the icon was when it was clicked.
    anchor: Mutex<Option<Rect>>,
    hidden: Mutex<Option<Instant>>,
    look: Mutex<Option<(Look, bool)>>,
}

fn look(snapshot: &Snapshot) -> Look {
    let state = |s| snapshot.overview.networks.iter().any(|n| n.managed && n.state == s);
    if snapshot.helper == HelperStatus::Stopped || state(NetworkState::NeedsLogin) || state(NetworkState::Error) {
        Look::Attention
    } else if state(NetworkState::Connected) {
        Look::On
    } else {
        Look::Off
    }
}

/// `light` is the variant for a dark bar.
fn icon(look: Look, light: bool) -> Image<'static> {
    match (look, light) {
        (Look::On, false) => include_image!("icons/tray/on-dark.png"),
        (Look::On, true) => include_image!("icons/tray/on-light.png"),
        (Look::Off, false) => include_image!("icons/tray/off-dark.png"),
        (Look::Off, true) => include_image!("icons/tray/off-light.png"),
        (Look::Attention, false) => include_image!("icons/tray/attention-dark.png"),
        (Look::Attention, true) => include_image!("icons/tray/attention-light.png"),
    }
}

#[cfg(windows)]
fn dark_bar(_: &TrayIcon) -> bool {
    crate::window::personalize("SystemUsesLightTheme") != Some(1)
}

#[cfg(target_os = "macos")]
fn dark_bar(tray: &TrayIcon) -> bool {
    // The menu bar follows the wallpaper, not the theme of the system or of the app.
    let look = tray.with_inner_tray_icon(|tray| {
        let main = objc2::MainThreadMarker::new()?;
        let button = tray.ns_status_item()?.button(main)?;
        Some(objc2_app_kit::NSAppearanceCustomization::effectiveAppearance(&*button).name().to_string())
    });
    look.ok().flatten().is_some_and(|name| name.contains("Dark"))
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    app.manage(Panel::default());
    let panel = WebviewWindowBuilder::new(app, "tray", WebviewUrl::default())
        .title("ZeroHub")
        .inner_size(WIDTH, 300.0)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(true)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .skip_taskbar(true)
        .visible(false)
        .on_navigation(is_own_page)
        .build()?;
    let handle = app.clone();
    panel.on_window_event(move |event| {
        if let WindowEvent::Focused(false) = event {
            hide(&handle);
        }
    });
    TrayIconBuilder::with_id(ID)
        .icon_templated(icon(Look::Off, cfg!(windows)))
        .tooltip("ZeroHub")
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { rect, button, button_state: MouseButtonState::Up, .. } = event
                && button != MouseButton::Middle
            {
                toggle(tray.app_handle(), rect);
            }
        })
        .build(app)?;
    Ok(())
}

pub fn update(app: &AppHandle, snapshot: &Snapshot) {
    let Some(tray) = app.tray_by_id(ID) else { return };
    let _ = tray.set_visible(snapshot.settings.tray);
    let next = (look(snapshot), dark_bar(&tray));
    let panel = app.state::<Panel>();
    let mut last = panel.look.lock().unwrap_or_else(|p| p.into_inner());
    if *last == Some(next) {
        return;
    }
    *last = Some(next);
    // A template takes the color of the menu bar, and would lose the orange of the dot.
    let template = cfg!(target_os = "macos") && next.0 != Look::Attention;
    let image = Some(icon(next.0, next.1 && !template));
    let _ = if template { tray.set_icon_templated(image) } else { tray.set_icon(image) };
}

fn hide(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("tray") {
        let _ = window.hide();
        *app.state::<Panel>().hidden.lock().unwrap_or_else(|p| p.into_inner()) = Some(Instant::now());
    }
}

fn toggle(app: &AppHandle, rect: Rect) {
    let Some(window) = app.get_webview_window("tray") else { return };
    let panel = app.state::<Panel>();
    // The click that closes the panel first takes its focus, which already hides it.
    let just_hidden = panel.hidden.lock().unwrap_or_else(|p| p.into_inner()).is_some_and(|t| t.elapsed() < Duration::from_millis(250));
    if just_hidden || window.is_visible().unwrap_or(false) {
        return hide(app);
    }
    *panel.anchor.lock().unwrap_or_else(|p| p.into_inner()) = Some(rect);
    place(app);
    let _ = window.show();
    let _ = window.set_focus();
}

/// Follows the height of the content.
pub fn resize(app: &AppHandle, height: f64) {
    let Some(window) = app.get_webview_window("tray") else { return };
    if height.is_finite() {
        let _ = window.set_size(tauri::LogicalSize::new(WIDTH, height.clamp(100.0, 900.0)));
        place(app);
    }
}

/// Puts the panel next to the icon and inside the screen.
fn place(app: &AppHandle) {
    let anchor = *app.state::<Panel>().anchor.lock().unwrap_or_else(|p| p.into_inner());
    let (Some(rect), Some(window)) = (anchor, app.get_webview_window("tray")) else { return };
    let scale = window.scale_factor().unwrap_or(1.0);
    let (icon, icon_size) = (rect.position.to_physical::<f64>(scale), rect.size.to_physical::<f64>(scale));
    let Ok(size) = window.outer_size() else { return };
    let (width, height, gap) = (f64::from(size.width), f64::from(size.height), GAP * scale);
    let mut x = icon.x + (icon_size.width - width) / 2.0;
    let mut y = if cfg!(windows) { icon.y - height - gap } else { icon.y + icon_size.height + gap };
    if let Ok(Some(monitor)) = app.monitor_from_point(icon.x, icon.y) {
        let area = monitor.work_area();
        let (left, top) = (f64::from(area.position.x), f64::from(area.position.y));
        let (right, bottom) = (left + f64::from(area.size.width), top + f64::from(area.size.height));
        x = x.min(right - width - gap).max(left + gap);
        y = y.min(bottom - height - gap).max(top + gap.min(4.0));
    }
    let _ = window.set_position(PhysicalPosition::new(x, y));
}

fn main() {
    // Listing the commands makes Tauri refuse every one that no capability allows.
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
        "snapshot", "change", "add_network", "import_profiles", "connect", "cancel_login", "remove_network",
        "copy_address", "copy_details", "set_up", "use_service", "update_service", "restart_helper", "open_console", "set_settings", "set_launch_at_login", "open_main", "quit", "resize_tray",
    ])))
    .expect("tauri build");
}

fn main() {
    #[cfg(feature = "desktop")]
    {
        println!("cargo:rerun-if-changed=icons");
        let manifest = tauri_build::AppManifest::new().commands(&[
            "load_configuration",
            "save_configuration",
            "list_presets",
            "load_preset",
            "save_preset",
            "delete_preset",
            "system_accent_color",
            "list_variables",
            "validate_template",
            "scan_entries",
            "scan_folder_contents",
            "preview_rename",
            "execute_rename",
            "list_history",
            "clear_history",
            "get_rename_log_status",
            "open_rename_log",
            "undo_rename",
        ]);
        tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
            .expect("Unable to configure Tauri");
    }
}

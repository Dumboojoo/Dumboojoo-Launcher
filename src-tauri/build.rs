fn main() {
    // Only commands listed here can be allowed by a capability file.
    let commands = tauri_build::AppManifest::new().commands(&[
        "app_info",
        "startup_check",
        "get_settings",
        "set_language",
        "list_games",
        "check_game_files",
        "inspect_game_file",
        "add_game",
        "update_game",
        "relocate_game",
        "scan_source",
        "import_games",
        "remove_game",
        "set_favorite",
        "launch_game",
        "open_game_folder",
        "list_collections",
        "create_collection",
        "rename_collection",
        "delete_collection",
        "set_game_collections",
        "open_log_file",
        "open_data_folder",
        "open_repository",
        "report_frontend_error",
    ]);
    if let Err(error) =
        tauri_build::try_build(tauri_build::Attributes::new().app_manifest(commands))
    {
        eprintln!("{error:#}");
        std::process::exit(1);
    }
}

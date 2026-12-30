mod artwork;
mod artwork_protocol;
mod brand;
mod commands;
mod db;
mod errors;
mod history;
mod library;
mod logging;
mod platform;
mod playtime;
mod settings;
mod sources;
mod state;
mod storage;

use std::{error::Error, path::PathBuf};

use tauri::{App, AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, window::Color};

use state::AppState;

const MAIN_WINDOW: &str = "main";
/// Same as `--dl-bg` in the interface, so that no white flash appears.
const BACKGROUND: Color = Color(12, 12, 12, 255);

pub fn run() {
    let result = tauri::Builder::default()
        // Must be the first plugin. A second start only shows the open window.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            show_main_window(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .register_asynchronous_uri_scheme_protocol(
            artwork_protocol::SCHEME,
            artwork_protocol::handle,
        )
        .setup(|app| {
            // Returning the error would end the app without a word.
            if let Err(error) = setup(app) {
                fail_to_start(&*error);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::startup_check,
            commands::get_settings,
            commands::set_language,
            commands::games::list_games,
            commands::games::check_game_files,
            commands::games::inspect_game_file,
            commands::games::add_game,
            commands::games::update_game,
            commands::games::relocate_game,
            commands::import::scan_source,
            commands::import::import_games,
            commands::games::remove_game,
            commands::games::set_favorite,
            commands::games::launch_game,
            commands::games::open_game_folder,
            commands::games::list_collections,
            commands::games::create_collection,
            commands::games::rename_collection,
            commands::games::delete_collection,
            commands::games::set_game_collections,
            commands::set_cover_colors,
            commands::games::game_achievements,
            commands::playtime::running_games,
            commands::playtime::stop_measuring,
            commands::playtime::refresh_playtimes,
            commands::artwork::pick_picture,
            commands::artwork::suggest_pictures,
            commands::artwork::load_missing_pictures,
            commands::artwork::set_steam_grid_db,
            commands::artwork::artwork_key_status,
            commands::artwork::test_artwork_key,
            commands::artwork::save_artwork_key,
            commands::artwork::delete_artwork_key,
            commands::artwork::open_artwork_key_page,
            commands::artwork::game_colors,
            commands::statistics::statistics,
            commands::statistics::year_review,
            commands::statistics::goal_book,
            commands::statistics::add_goal,
            commands::statistics::update_goal,
            commands::statistics::delete_goal,
            commands::statistics::set_goal_done,
            commands::profile::get_profile,
            commands::profile::save_profile,
            commands::storage::list_drives,
            commands::storage::measure_sizes,
            commands::storage::measure_size,
            commands::storage::check_size_folder,
            commands::storage::set_size_folder,
            commands::storage::open_in_launcher,
            commands::open_log_file,
            commands::open_data_folder,
            commands::open_repository,
            commands::report_frontend_error,
        ])
        .build(tauri::generate_context!());

    match result {
        Ok(app) => app.run(|app, event| {
            if let RunEvent::Exit = event
                && let Some(state) = app.try_state::<AppState>()
            {
                state.tracker.note_all(&state);
            }
        }),
        Err(error) => fail_to_start(&error),
    }
}

/// There is no window yet, so the system shows the message. The chosen language
/// is not known either, so it is in both.
fn fail_to_start(error: &dyn Error) -> ! {
    let details = errors::redact(&error.to_string());
    log::error!("The app could not start: {details}");
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(brand::APP_NAME)
        .set_description(format!(
            "Hier ist ein Fehler aufgetreten: {name} konnte nicht gestartet werden. \
             Starte den Computer neu und versuche es noch einmal.\n\n\
             An error has occurred: {name} could not be started. \
             Restart your computer and try again.\n\nAPP_START\n{details}",
            name = brand::APP_NAME
        ))
        .show();
    std::process::exit(1);
}

fn setup(app: &mut App) -> Result<(), Box<dyn Error>> {
    // A log file that cannot be written is no reason to keep the games locked away.
    if let Err(error) = app.handle().plugin(logging::plugin()) {
        eprintln!("No log file: {error}");
    }
    logging::log_panics();
    log::info!(
        "{} {} on {}",
        brand::APP_NAME,
        app.package_info().version,
        platform::NAME
    );
    app.manage(AppState::new(data_dir(app)?, app.path().app_log_dir()?));

    let builder = WebviewWindowBuilder::new(app, MAIN_WINDOW, WebviewUrl::default())
        .title(brand::APP_NAME)
        .inner_size(1280.0, 800.0)
        .min_inner_size(900.0, 600.0)
        .center()
        .background_color(BACKGROUND)
        // The interface never leaves its own page.
        .on_navigation(|url| {
            url.scheme() == "tauri"
                || url.host_str() == Some("tauri.localhost")
                || (cfg!(debug_assertions) && url.host_str() == Some("localhost"))
        });
    platform::configure_window(builder).build()?;
    Ok(())
}

/// Development builds can use another folder, so tests never touch a real library.
fn data_dir(app: &App) -> tauri::Result<PathBuf> {
    if cfg!(debug_assertions)
        && let Some(folder) = std::env::var_os("DUMBOOJOO_DATA_DIR")
    {
        return Ok(PathBuf::from(folder));
    }
    app.path().app_local_data_dir()
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

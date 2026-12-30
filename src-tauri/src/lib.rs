mod artwork;
mod artwork_protocol;
mod brand;
mod commands;
mod controller;
mod db;
mod errors;
mod history;
mod library;
mod logging;
mod menu;
mod mods;
mod platform;
mod playtime;
mod quick;
mod settings;
mod shortcut;
mod sources;
mod state;
mod storage;
mod transfer;
mod tray;
mod updates;

use std::{error::Error, path::PathBuf, sync::atomic::Ordering};

use tauri::{
    App, AppHandle, Emitter, Manager, RunEvent, Url, WebviewUrl, WebviewWindowBuilder, Window,
    WindowEvent, window::Color,
};

use controller::Controllers;
use state::AppState;

const MAIN_WINDOW: &str = "main";
const LEAVE_BIG_SCREEN: &str = "leave-big-screen";
/// Same as `--dl-bg` in the interface, so that no white flash appears.
const BACKGROUND: Color = Color(12, 12, 12, 255);

pub fn run() {
    // Scripts of mods run in a process of their own, see `engine.rs`.
    if std::env::args().nth(1).as_deref() == Some(mods::engine::ARGUMENT) {
        return mods::engine::main();
    }
    let mut builder = tauri::Builder::default();
    // Must be the first plugin. A second start only shows the open window. A test with
    // its own data must not end up in the app the user has open.
    if test_folder().is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, arguments, _| {
            let asked = |argument: &str| arguments.iter().any(|one| one == argument);
            if asked(quick::ARGUMENT) {
                quick::show(app);
                return;
            }
            show_main_window(app);
            if asked(mods::SAFE_MODE)
                && let Some(state) = app.try_state::<AppState>()
                && let Err(error) = state.mods.set_safe_mode(app, true)
            {
                error.log();
            }
        }));
    }
    let result = builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .register_asynchronous_uri_scheme_protocol(
            artwork_protocol::SCHEME,
            artwork_protocol::handle,
        )
        .on_menu_event(tray::on_menu_event)
        .setup(|app| {
            // Returning the error would end the app without a word.
            if let Err(error) = setup(app) {
                fail_to_start(&*error);
            }
            Ok(())
        })
        .on_window_event(on_window_event)
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::startup_check,
            commands::get_settings,
            commands::set_language,
            commands::set_welcome_open,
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
            commands::window::controller,
            commands::window::controller_input,
            commands::window::set_big_screen,
            commands::window::quit,
            commands::window::show_main,
            commands::window::open_quick_start,
            commands::window::hide_quick_start,
            commands::window::quick_shortcut,
            commands::window::set_quick_shortcut,
            commands::window::set_keep_running,
            commands::window::set_tray_labels,
            commands::mods::list_mods,
            commands::mods::mod_look,
            commands::mods::install_mod,
            commands::mods::enable_mod,
            commands::mods::disable_mod,
            commands::mods::remove_mod,
            commands::mods::reload_mods,
            commands::mods::set_safe_mode,
            commands::mods::mods_ready,
            commands::mods::open_mods_folder,
            commands::mods::open_mod_guide,
            commands::mods::show_mod_panels,
            commands::mods::click_mod_button,
            commands::transfer::export_library,
            commands::transfer::inspect_backup,
            commands::transfer::import_library,
            commands::transfer::open_backups_folder,
            commands::updates::check_for_update,
            commands::updates::install_update,
            commands::updates::stop_update,
            commands::updates::finished_update,
            commands::updates::set_check_updates,
            commands::updates::open_download_page,
            commands::window::set_menu_labels,
            commands::report_frontend_error,
        ])
        .build(tauri::generate_context!());

    match result {
        Ok(app) => app.run(|app, event| match event {
            RunEvent::Exit => {
                if let Some(state) = app.try_state::<AppState>() {
                    state.tracker.note_all(&state);
                    state.mods.closed();
                }
            }
            RunEvent::ExitRequested { api, .. } if is_installing(app) => api.prevent_exit(),
            // A click on the symbol in the Dock.
            #[cfg(target_os = "macos")]
            RunEvent::Reopen { .. } => show_main_window(app),
            _ => {}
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
    let data = data_dir(app)?;
    transfer::clean(&data);
    app.manage(AppState::new(data, app.path().app_log_dir()?));

    let builder = new_window(app.handle(), MAIN_WINDOW)
        .inner_size(1280.0, 800.0)
        .min_inner_size(900.0, 600.0)
        .center();
    platform::configure_window(builder).build()?;

    app.state::<AppState>().shortcut.prepare(app.handle());
    Controllers::start(app.handle());
    if std::env::args().any(|one| one == quick::ARGUMENT) {
        quick::show(app.handle());
    }
    Ok(())
}

/// What both windows have in common.
fn new_window<'a>(
    app: &'a AppHandle,
    label: &str,
) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    let builder = WebviewWindowBuilder::new(app, label, WebviewUrl::default())
        .title(brand::APP_NAME)
        .background_color(BACKGROUND)
        .on_navigation(stays_inside);
    match test_folder() {
        // Two apps cannot share the files of the browser if one of them is a test.
        Some(folder) => builder.data_directory(folder.join("webview")),
        None => builder,
    }
}

/// The interface never leaves its own page.
fn stays_inside(url: &Url) -> bool {
    url.scheme() == "tauri"
        || url.host_str() == Some("tauri.localhost")
        || (cfg!(debug_assertions) && url.host_str() == Some("localhost"))
}

fn on_window_event(window: &Window, event: &WindowEvent) {
    let app = window.app_handle();
    match (window.label(), event) {
        (MAIN_WINDOW, WindowEvent::Focused(focused)) => {
            if let Some(state) = app.try_state::<AppState>() {
                state.controllers.set_focused(*focused);
            }
        }
        (MAIN_WINDOW, WindowEvent::CloseRequested { api, .. }) => {
            if is_installing(app) {
                api.prevent_close();
            } else if tray::is_shown(app) {
                api.prevent_close();
                close_to_background(window);
            } else {
                // The hidden search window would keep the app alive.
                app.exit(0);
            }
        }
        // It works like a menu: a click somewhere else closes it.
        (quick::WINDOW, WindowEvent::Focused(false)) => quick::hide(app),
        _ => {}
    }
}

/// Ending now could leave half an app behind. It only takes a moment.
fn is_installing(app: &AppHandle) -> bool {
    app.try_state::<AppState>()
        .is_some_and(|state| state.updates.is_installing())
}

fn close_to_background(window: &Window) {
    let app = window.app_handle();
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    // macOS would leave an empty black screen behind. So the first time only ends the
    // full screen.
    if cfg!(target_os = "macos") && window.is_fullscreen().unwrap_or(false) {
        let left = if state.big_screen.load(Ordering::Relaxed) {
            app.emit_to(MAIN_WINDOW, LEAVE_BIG_SCREEN, ())
        } else {
            window.set_fullscreen(false)
        };
        if let Err(error) = left {
            log::warn!("The full screen could not be left: {error}");
        }
        return;
    }
    match window.hide() {
        Ok(()) => state.closed.store(true, Ordering::Relaxed),
        Err(error) => log::warn!("The window could not be hidden: {error}"),
    }
}

/// Development builds can use another folder, so tests never touch a real library.
fn test_folder() -> Option<PathBuf> {
    let folder = std::env::var_os("DUMBOOJOO_DATA_DIR")?;
    cfg!(debug_assertions).then(|| PathBuf::from(folder))
}

fn data_dir(app: &App) -> tauri::Result<PathBuf> {
    match test_folder() {
        Some(folder) => Ok(folder),
        None => app.path().app_local_data_dir(),
    }
}

fn show_main_window(app: &AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        state.closed.store(false, Ordering::Relaxed);
    }
    // The quick start may have hidden the app as a whole.
    #[cfg(target_os = "macos")]
    let _ = app.show();
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

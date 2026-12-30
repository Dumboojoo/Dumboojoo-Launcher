import { Channel, convertFileSrc, invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import type {
  BackupInfo,
  Achievements,
  AppError,
  AppInfo,
  Collection,
  Colors,
  Drive,
  FolderCheck,
  Game,
  GameFileSuggestion,
  GameForm,
  GoalBook,
  GoalForm,
  ImportPreview,
  ImportProgress,
  ImportReport,
  KeyStatus,
  LanguagePack,
  LauncherId,
  ModList,
  ModPermission,
  ModPlace,
  NewVersion,
  PictureKind,
  Profile,
  ProfileForm,
  QuickShortcut,
  Running,
  Settings,
  SizeProgress,
  Statistics,
  Suggestions,
  ThemeLook,
  YearReview,
} from "./types";
import type { PadStyle, Snapshot } from "./pad";

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  startupCheck: () => invoke<void>("startup_check"),
  getSettings: () => invoke<Settings>("get_settings"),
  setLanguage: (language: string) => invoke<void>("set_language", { language }),
  setWelcomeOpen: (open: boolean) => invoke<void>("set_welcome_open", { open }),
  setCoverColors: (enabled: boolean) => invoke<void>("set_cover_colors", { enabled }),
  listGames: () => invoke<Game[]>("list_games"),
  checkGameFiles: () => invoke<number[]>("check_game_files"),
  inspectGameFile: (path: string) => invoke<GameFileSuggestion>("inspect_game_file", { path }),
  addGame: (path: string, form: GameForm) => invoke<Game>("add_game", { path, form }),
  updateGame: (id: number, form: GameForm) => invoke<Game>("update_game", { id, form }),
  relocateGame: (id: number, path: string) => invoke<Game>("relocate_game", { id, path }),
  scanSource: (source: LauncherId, account: string | null) =>
    invoke<ImportPreview>("scan_source", { source, account }),
  importGames: (
    source: LauncherId,
    account: string | null,
    chosen: Record<string, string>,
    progress: (progress: ImportProgress) => void,
  ) => {
    const onProgress = new Channel<ImportProgress>(progress);
    return invoke<ImportReport>("import_games", { source, account, chosen, onProgress });
  },
  removeGame: (id: number) => invoke<void>("remove_game", { id }),
  setFavorite: (id: number, favorite: boolean) => invoke<void>("set_favorite", { id, favorite }),
  launchGame: (id: number) => invoke<Game>("launch_game", { id }),
  gameAchievements: (id: number, language: string) =>
    invoke<Achievements | null>("game_achievements", { id, language }),
  gameColors: (id: number) => invoke<Colors | null>("game_colors", { id }),
  runningGames: () => invoke<Running[]>("running_games"),
  stopMeasuring: (id: number) => invoke<void>("stop_measuring", { id }),
  refreshPlaytimes: () => invoke<Game[]>("refresh_playtimes"),
  pickPicture: (path: string) => invoke<string>("pick_picture", { path }),
  suggestPictures: (kind: PictureKind, id: number | null, name: string, chosen: number | null) =>
    invoke<Suggestions>("suggest_pictures", { kind, id, name, chosen }),
  loadMissingPictures: (found: (game: Game) => void) => {
    const onGame = new Channel<Game>(found);
    return invoke<number>("load_missing_pictures", { onGame });
  },
  setSteamGridDb: (enabled: boolean) => invoke<void>("set_steam_grid_db", { enabled }),
  artworkKeyStatus: () => invoke<KeyStatus>("artwork_key_status"),
  testArtworkKey: (key: string | null) => invoke<void>("test_artwork_key", { key }),
  saveArtworkKey: (key: string) => invoke<KeyStatus>("save_artwork_key", { key }),
  deleteArtworkKey: () => invoke<KeyStatus>("delete_artwork_key"),
  openArtworkKeyPage: () => invoke<void>("open_artwork_key_page"),
  openGameFolder: (id: number) => invoke<void>("open_game_folder", { id }),
  listCollections: () => invoke<Collection[]>("list_collections"),
  createCollection: (name: string) => invoke<Collection>("create_collection", { name }),
  renameCollection: (id: number, name: string) =>
    invoke<Collection>("rename_collection", { id, name }),
  deleteCollection: (id: number) => invoke<void>("delete_collection", { id }),
  setGameCollections: (id: number, collections: number[]) =>
    invoke<void>("set_game_collections", { id, collections }),
  statistics: () => invoke<Statistics>("statistics"),
  yearReview: (year: number) => invoke<YearReview>("year_review", { year }),
  goalBook: () => invoke<GoalBook>("goal_book"),
  addGoal: (game: number, form: GoalForm) => invoke<void>("add_goal", { game, form }),
  updateGoal: (id: number, form: GoalForm) => invoke<void>("update_goal", { id, form }),
  deleteGoal: (id: number) => invoke<void>("delete_goal", { id }),
  setGoalDone: (id: number, done: boolean) => invoke<void>("set_goal_done", { id, done }),
  getProfile: () => invoke<Profile>("get_profile"),
  saveProfile: (form: ProfileForm) => invoke<Profile>("save_profile", { form }),
  listDrives: () => invoke<Drive[]>("list_drives"),
  /** Measures what is unknown or old, or everything `again`. */
  measureSizes: (again: boolean, progress: (progress: SizeProgress) => void) => {
    const onProgress = new Channel<SizeProgress>(progress);
    return invoke<{ gameId: number; error: AppError }[]>("measure_sizes", { again, onProgress });
  },
  measureSize: (id: number) => invoke<Game>("measure_size", { id }),
  checkSizeFolder: (id: number, folder: string | null) =>
    invoke<FolderCheck>("check_size_folder", { id, folder }),
  setSizeFolder: (id: number, folder: string) => invoke<Game>("set_size_folder", { id, folder }),
  openInLauncher: (id: number) => invoke<void>("open_in_launcher", { id }),
  controller: () => invoke<{ connected: PadStyle | null; listening: boolean }>("controller"),
  controllerInput: (snapshot: Snapshot) => invoke<void>("controller_input", { snapshot }),
  setBigScreen: (enabled: boolean) => invoke<void>("set_big_screen", { enabled }),
  quit: () => invoke<void>("quit"),
  showMain: () => invoke<void>("show_main"),
  openQuickStart: () => invoke<void>("open_quick_start"),
  hideQuickStart: () => invoke<void>("hide_quick_start"),
  quickShortcut: () => invoke<QuickShortcut>("quick_shortcut"),
  /** `null` switches it off. */
  setQuickShortcut: (keys: string | null) => invoke<QuickShortcut>("set_quick_shortcut", { keys }),
  setKeepRunning: (enabled: boolean) => invoke<void>("set_keep_running", { enabled }),
  setTrayLabels: (labels: { open: string; quick: string; quit: string }) =>
    invoke<void>("set_tray_labels", { labels }),
  listMods: () => invoke<ModList>("list_mods"),
  modLook: () => invoke<{ theme: ThemeLook | null; languages: LanguagePack[] }>("mod_look"),
  installMod: (path: string) => invoke<{ id: string; replaced: boolean }>("install_mod", { path }),
  enableMod: (id: string, permissions: ModPermission[], script: boolean) =>
    invoke<void>("enable_mod", { id, permissions, script }),
  disableMod: (id: string) => invoke<void>("disable_mod", { id }),
  removeMod: (folder: string) => invoke<void>("remove_mod", { folder }),
  reloadMods: () => invoke<void>("reload_mods"),
  setSafeMode: (enabled: boolean) => invoke<void>("set_safe_mode", { enabled }),
  modsReady: (finished: boolean) => invoke<void>("mods_ready", { finished }),
  openModsFolder: () => invoke<void>("open_mods_folder"),
  openModGuide: () => invoke<void>("open_mod_guide"),
  showModPanels: (place: ModPlace | null, game: number | null) =>
    invoke<void>("show_mod_panels", { place, game }),
  clickModButton: (id: string, action: number) => invoke<void>("click_mod_button", { id, action }),
  exportLibrary: (path: string) => invoke<BackupInfo>("export_library", { path }),
  /** Looks into a backup without changing anything. */
  inspectBackup: (path: string) => invoke<BackupInfo>("inspect_backup", { path }),
  importLibrary: (path: string) => invoke<void>("import_library", { path }),
  openBackupsFolder: () => invoke<void>("open_backups_folder"),
  /** `null` if this is the newest version. */
  checkForUpdate: () => invoke<NewVersion | null>("check_for_update"),
  /** Ends the app if it works. `false` if it was stopped. */
  installUpdate: (progress: (progress: { done: number; total: number | null }) => void) => {
    const onProgress = new Channel<{ done: number; total: number | null }>(progress);
    return invoke<boolean>("install_update", { onProgress });
  },
  stopUpdate: () => invoke<void>("stop_update"),
  /** The version an update has just brought, only once. */
  finishedUpdate: () => invoke<string | null>("finished_update"),
  setCheckUpdates: (enabled: boolean) => invoke<void>("set_check_updates", { enabled }),
  openDownloadPage: () => invoke<void>("open_download_page"),
  setMenuLabels: (labels: Record<string, string>) => invoke<void>("set_menu_labels", { labels }),
  openLogFile: () => invoke<void>("open_log_file"),
  openDataFolder: () => invoke<void>("open_data_folder"),
  openRepository: () => invoke<void>("open_repository"),
  reportFrontendError: (message: string) => invoke<void>("report_frontend_error", { message }),
};

export function artworkUrl(name: string): string {
  return convertFileSrc(name, "artwork");
}

/** A picture that was chosen but is not part of the library yet. */
export function pickUrl(pick: string): string {
  return `${convertFileSrc("pick", "artwork")}/${pick}`;
}

/** A file of the active theme. */
export function themeUrl(kind: "background" | "font", stamp: string): string {
  return `${convertFileSrc("theme", "artwork")}/${kind}/${stamp}`;
}

/** Resolves to `null` if the user closes the dialog. */
export function pickFile(title: string, filterName: string, extensions: string[]) {
  const filters = extensions.length > 0 ? [{ name: filterName, extensions }] : [];
  return open({ title, filters, multiple: false, directory: false });
}

export function pickBackup(title: string, filterName: string) {
  return pickFile(title, filterName, ["zip"]);
}

/** Asks where to save. The system itself warns before a file is replaced. */
export function saveBackup(title: string, filterName: string, defaultPath: string) {
  return save({ title, defaultPath, filters: [{ name: filterName, extensions: ["zip"] }] });
}

export function pickFolder(title: string) {
  return open({ title, multiple: false, directory: true });
}

/** Errors from Rust already have the right shape. Everything else is a bug in the interface. */
export function toAppError(error: unknown): AppError {
  if (typeof error === "object" && error !== null && "code" in error && "cause" in error) {
    return error as AppError;
  }
  const details = error instanceof Error ? (error.stack ?? error.message) : String(error);
  api.reportFrontendError(details).catch(() => {});
  return { code: "INTERNAL", cause: "unknown", params: {}, details };
}

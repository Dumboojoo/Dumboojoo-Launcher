import { Channel, convertFileSrc, invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  AppError,
  AppInfo,
  Collection,
  Game,
  GameFileSuggestion,
  GameForm,
  ImportPreview,
  ImportProgress,
  ImportReport,
  LauncherId,
  Settings,
} from "./types";

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  startupCheck: () => invoke<void>("startup_check"),
  getSettings: () => invoke<Settings>("get_settings"),
  setLanguage: (language: string) => invoke<void>("set_language", { language }),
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
  openGameFolder: (id: number) => invoke<void>("open_game_folder", { id }),
  listCollections: () => invoke<Collection[]>("list_collections"),
  createCollection: (name: string) => invoke<Collection>("create_collection", { name }),
  renameCollection: (id: number, name: string) =>
    invoke<Collection>("rename_collection", { id, name }),
  deleteCollection: (id: number) => invoke<void>("delete_collection", { id }),
  setGameCollections: (id: number, collections: number[]) =>
    invoke<void>("set_game_collections", { id, collections }),
  openLogFile: () => invoke<void>("open_log_file"),
  openDataFolder: () => invoke<void>("open_data_folder"),
  openRepository: () => invoke<void>("open_repository"),
  reportFrontendError: (message: string) => invoke<void>("report_frontend_error", { message }),
};

export function artworkUrl(name: string): string {
  return convertFileSrc(name, "artwork");
}

/** Resolves to `null` if the user closes the dialog. */
export function pickFile(title: string, filterName: string, extensions: string[]) {
  const filters = extensions.length > 0 ? [{ name: filterName, extensions }] : [];
  return open({ title, filters, multiple: false, directory: false });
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

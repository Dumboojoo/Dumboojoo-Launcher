/** Other launchers games can be imported from. */
export type LauncherId = "steam" | "epic";
export type SourceId = "manual" | LauncherId;

export const PICTURE_KINDS = ["cover", "hero", "logo", "icon"] as const;
export type PictureKind = (typeof PICTURE_KINDS)[number];
/** File names, to be used with `artworkUrl`. */
export type Pictures = Record<PictureKind, string | null>;

export interface Game {
  id: number;
  source: SourceId;
  name: string;
  sourceName: string;
  execPath: string | null;
  installDir: string | null;
  launchArgs: string;
  workingDir: string | null;
  runAsAdmin: boolean;
  favorite: boolean;
  missing: boolean;
  /** The user's own pictures. They win over the ones from the source. */
  pictures: Pictures;
  sourcePictures: Pictures;
  /** `null` if the launcher the game comes from does not count. */
  sourcePlaytimeMinutes: number | null;
  previousPlaytimeMinutes: number;
  /** The total to show. */
  playtimeMinutes: number;
  /** Unix time in seconds. */
  addedAt: number;
  lastPlayedAt: number | null;
  collections: number[];
}

export interface Collection {
  id: number;
  name: string;
}

/** `pick` is an id from `pickPicture` or `suggestPictures`. */
export type PictureChange = { action: "remove" } | { action: "replace"; pick: string };

export interface GameForm {
  name: string;
  launchArgs: string;
  workingDir: string | null;
  runAsAdmin: boolean;
  previousPlaytimeMinutes: number;
  /** Pictures that are not listed stay as they are. */
  pictures: Partial<Record<PictureKind, PictureChange>>;
}

export interface GameFileSuggestion {
  path: string;
  name: string;
  installDir: string | null;
}

export interface ImportCandidate {
  sourceId: string;
  name: string;
  playtimeMinutes: number | null;
  known: boolean;
}

export interface Account {
  id: string;
  name: string;
}

export interface ImportPreview {
  games: ImportCandidate[];
  problems: AppError[];
  accounts: Account[];
  account: string | null;
}

export interface ImportProgress {
  done: number;
  total: number;
}

export interface ImportProblem {
  game: string;
  error: AppError;
}

export interface ImportReport {
  imported: number;
  problems: ImportProblem[];
}

export interface AppInfo {
  name: string;
  author: string;
  version: string;
  repositoryUrl: string;
  platform: "windows" | "macos" | "linux";
  canRunAsAdmin: boolean;
  canSetWorkingDir: boolean;
  gameFileExtensions: string[];
}

export interface Settings {
  language: string | null;
  coverColors: boolean;
  steamGridDb: boolean;
}

export interface Suggestions {
  matches: { id: number; name: string }[];
  chosen: number | null;
  pictures: string[];
}

export interface KeyStatus {
  present: boolean;
  onlyThisSession: boolean;
}

export interface Colors {
  accent: string;
  glow: string;
  tint: string;
}

export interface Achievement {
  /** `null` for a hidden one that is still locked. */
  name: string | null;
  description: string | null;
  unlocked: boolean;
  unlockedAt: number | null;
  /** Share of all players in percent. */
  rarity: number | null;
}

export interface Achievements {
  unlocked: number;
  total: number;
  list: Achievement[];
}

export interface Running {
  gameId: number;
  startedAt: number;
}

export interface AppError {
  code: string;
  cause: string;
  params: Record<string, string>;
  details: string;
}

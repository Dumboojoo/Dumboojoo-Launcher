/** Other launchers games can be imported from. */
export type LauncherId = "steam" | "epic";
export type SourceId = "manual" | LauncherId;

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
  coverImage: string | null;
  heroImage: string | null;
  sourceCover: string | null;
  sourceHero: string | null;
  sourcePlaytimeMinutes: number | null;
  /** Unix time in seconds. */
  addedAt: number;
  lastPlayedAt: number | null;
  collections: number[];
}

export interface Collection {
  id: number;
  name: string;
}

export type ImageChange =
  { action: "keep" } | { action: "remove" } | { action: "replace"; path: string };

export interface GameForm {
  name: string;
  launchArgs: string;
  workingDir: string | null;
  runAsAdmin: boolean;
  cover: ImageChange;
  hero: ImageChange;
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
}

export interface AppError {
  code: string;
  cause: string;
  params: Record<string, string>;
  details: string;
}

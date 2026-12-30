export type SourceId = "manual";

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

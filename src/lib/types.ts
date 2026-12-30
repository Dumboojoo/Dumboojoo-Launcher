import type { Messages } from "./translate";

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
  /** Only for single games: the folder the user confirmed. */
  sizeFolder: string | null;
  sizeBytes: number | null;
  sizeMeasuredAt: number | null;
  /** Some files could not be read, so the real size is larger. */
  sizePartial: boolean;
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
  /** The system can show a symbol for an app without a window. */
  canKeepRunning: boolean;
  /** Without the key of the project there is nothing to look for. */
  canUpdate: boolean;
  /** The menus of an app are at the top of the screen. */
  hasMenuBar: boolean;
  gameFileExtensions: string[];
}

export interface Settings {
  language: string | null;
  coverColors: boolean;
  steamGridDb: boolean;
  keepRunning: boolean;
  checkUpdates: boolean;
  /** The first steps were begun, but not finished. */
  welcomeOpen: boolean;
}

export const MOD_PERMISSIONS = ["games", "events", "panels", "notifications", "storage"] as const;
export type ModPermission = (typeof MOD_PERMISSIONS)[number];
export type ModPlace = "home" | "game" | "statistics";

export interface ModInfo {
  folder: string;
  /** `null` if its mod.json cannot be read. */
  id: string | null;
  name: string;
  version: string;
  author: string;
  description: string;
  permissions: ModPermission[];
  hasTheme: boolean;
  hasScript: boolean;
  languages: string[];
  enabled: boolean;
  status: "off" | "on" | "asks" | "stopped" | "broken";
  problem: AppError | null;
}

export interface ModList {
  mods: ModInfo[];
  safeMode: "chosen" | "crashed" | null;
}

/** An area a script has drawn. */
export interface ModPanel {
  mod: string;
  name: string;
  place: ModPlace;
  game: number | null;
  title: string;
  content: (
    | { type: "text"; text: string }
    | { type: "stat"; label: string; value: string }
    | { type: "progress"; label: string; value: number }
    | { type: "list"; items: string[] }
    | { type: "button"; label: string; action: number }
  )[];
}

export interface ThemeLook {
  variables: Record<string, string>;
  light: boolean;
  coverColors: boolean;
  background: { stamp: string } | null;
  shade: number;
  font: { stamp: string } | null;
}

export interface LanguagePack {
  code: string;
  name: string;
  messages: Messages;
}

export interface QuickShortcut {
  supported: boolean;
  keys: string | null;
  /** Off, or another program uses the same keys. */
  active: boolean;
  /** Without support, the system's own settings can run this. */
  command: string | null;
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

export interface GameTime {
  gameId: number;
  seconds: number;
}

export interface Bucket {
  /** The first day, "2026-12-30". */
  start: string;
  games: GameTime[];
}

/** Only what was measured here. Other launchers only tell totals. */
export interface Statistics {
  measuredSince: string | null;
  days: Bucket[];
  weeks: Bucket[];
  months: Bucket[];
  years: number[];
}

export interface YearReview {
  year: number;
  seconds: number;
  daysPlayed: number;
  gamesPlayed: number;
  longestStreak: number;
  longestSession: GameTime | null;
  topGames: GameTime[];
  /** Seconds from January to December. */
  months: number[];
}

export const CONDITIONS = ["manual", "playtime", "session", "days"] as const;
export type Condition = (typeof CONDITIONS)[number];

export interface GoalForm {
  name: string;
  description: string;
  icon: string;
  condition: Condition;
  /** Minutes, or days for the condition "days". */
  target: number;
}

/** Made by the user for one game. */
export interface Goal extends GoalForm {
  id: number;
  gameId: number;
  current: number;
  unlockedAt: number | null;
}

/** A goal for the whole launcher. */
export interface Milestone {
  id: string;
  target: number;
  current: number;
  unlockedAt: number | null;
}

export interface GoalBook {
  milestones: Milestone[];
  goals: Goal[];
  news: { milestones: string[]; goals: number[] };
}

/** Something in the showcase of the profile. */
export type Shown = { kind: "milestone"; id: string } | { kind: "goal"; id: number };

export interface Profile {
  name: string;
  bio: string;
  avatar: string | null;
  banner: string | null;
  games: number[];
  showcase: Shown[];
}

export interface ProfileForm {
  name: string;
  bio: string;
  /** `null` leaves the picture as it is. */
  avatar: PictureChange | null;
  banner: PictureChange | null;
  games: number[];
  showcase: Shown[];
}

export interface Drive {
  path: string;
  name: string;
  total: number;
  free: number;
  games: number;
}

export interface SizeProgress {
  done: number;
  total: number;
  game: Game | null;
}

export interface FolderCheck {
  folder: string;
  problem: AppError | null;
  others: string[];
}

/** A version that is newer than this one. */
export interface NewVersion {
  version: string;
  notes: string;
  /** Why this copy of the app cannot replace itself. */
  obstacle: "package" | "wrong_place" | "locked" | null;
}

/** What a backup says about itself. */
export interface BackupInfo {
  version: string;
  createdAt: number;
  games: number;
  playtimeMinutes: number;
}

// StackMooa 공통 데이터 형식 v1 · What people did with the service today
// src-tauri/src/contracts/life.rs에서 만든 파일. 직접 고치지 않는다. 다시 만들기: npm run contracts

import type { IsoTime, StatusReason } from "./common.ts";

/**
 * - saved: a request that put new rows into a table. One request can save many rows, so these are saves and not rows.
 * - changed, removed: a request to change or remove rows. The log doesn't tell whether it met any, so nobody may say that something
 *   is gone.
 * - sign_in: name is password, anonymous, passkey, link_or_code or provider. A token that is renewed is no sign-in.
 * - new_account: name is empty, or by_admin. Accounts that begin with a code by SMS can't be told from sign-ins and are missing.
 * - upload: a file. name is empty.
 */
export type LifeKind = "saved" | "changed" | "removed" | "sign_in" | "new_account" | "upload";

/** So many in the five minutes from `at` on. A step without any is not in the list. */
export type LifeStep = { at: IsoTime; count: number };

export interface LifeAct {
  kind: LifeKind;
  /** The name of the table. "(other)" stands for names that looked like an id or an address. */
  name: string;
  /** How many today, as far as it was read (`readTo`). null if none was seen but not all of today is known. */
  count: number | null;
  /** The last one that was seen in the last thirty days, also if it was before today */
  lastAt: IsoTime;
  /**
   * Everything after `lastAt` was read, as far as `readTo`, so there was no later one. If false, there may be: the PC was off
   * for longer than a day, the log could not be read, or the list was too long. Then nobody may say that this was the last one.
   */
  isLastKnown: boolean;
  /**
   * Today, or on the day before `lastAt` if none was today, only a server with its own key wrote here, and no person or visitor.
   * Nobody may call that something people did.
   */
  isByServer: boolean;
  steps: LifeStep[];
}

/**
 * What can be said about saving today. Never "0 saved" by itself.
 *
 * - seen: `acts` says into which tables.
 * - only_changes: no save through the data API, but rows were changed or removed. `callsFunctions`: functions in the database were
 *   called too, and those may have saved something. Then nobody may say that nothing new was saved.
 * - only_functions: which table they write to is not known, nor whether they save anything.
 * - written_elsewhere: rows were written, but not through the data API. By whom is not known: it can be a job.
 * - none_seen: none was seen through the data API. `counterFrom`: since when the counter of the database stood still too.
 * - unknown: the question failed, was not asked yet, or not all of today was read.
 */
export type SavesToday =
  | { kind: "seen" }
  | { kind: "only_changes"; callsFunctions: boolean }
  | { kind: "only_functions" }
  | { kind: "written_elsewhere"; lastAt: IsoTime }
  | { kind: "none_seen"; counterFrom: IsoTime | null }
  | { kind: "unknown"; reason: StatusReason };

/** The table to show */
export interface LifeTable {
  name: string;
  /** Chosen by the person (`savesTable` in the settings of the service) and not by the app */
  isChosen: boolean;
}

/** What people did with the service today. "Today" begins at midnight of this PC. */
export interface SignsOfLife {
  dayStart: IsoTime;
  /** Up to when the log was read. null if never */
  readTo: IsoTime | null;
  /** Everything from the beginning of the day to `readTo` was read. */
  isWhole: boolean;
  /** The list was as long as it can be, so some names are missing today. */
  someMissing: boolean;
  saves: SavesToday;
  acts: LifeAct[];
  /** null if there is none to choose */
  table: LifeTable | null;
}

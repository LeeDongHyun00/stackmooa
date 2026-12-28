// What an item reports when several collectors serve it. Which of them decide is data: readBy in docs/stage1/registry/items.json.

import type { IsoTime } from "../../../docs/stage1/contracts/common.ts";
import type { CoverageUpdate } from "../../../docs/stage1/contracts/ingest.ts";
import type { ItemEntry } from "../../../docs/stage1/contracts/registry.ts";

/** What the last try of one collector says about the item. */
export type Answer = Omit<CoverageUpdate, "type" | "itemId" | "target">;

const byTime = (times: (IsoTime | null)[]): IsoTime[] => times.filter((one) => one !== null).toSorted((a, b) => Date.parse(a) - Date.parse(b));

const NEVER_ASKED: Answer = { capability: "on", reading: "unavailable", reason: "not_checked_yet", lastSuccessAt: null, lastAttemptAt: null, staleAfter: null };

/** What only the user can do something about comes first, or they may never hear of it. What was tried says more than what was not. As in collect/coverage.rs. */
const weightOf = ({ reason }: Answer): number =>
  (reason === "token_invalid" || reason === "token_expired" ? 3 : reason === "missing_permission" ? 2 : reason === "not_checked_yet" ? 0 : 1);

/**
 * An item was read only if every collector that decides was read. Otherwise the weightiest reason is told, the first of those that weigh the same.
 * The others do not count: if one of them fails, only its own values become unknown, and the rules that need them say so.
 */
export function readingOf(item: Pick<ItemEntry, "id" | "readBy">, target: string, answers: Record<string, Answer>): CoverageUpdate {
  const asked = item.readBy.map((collector) => answers[collector] ?? NEVER_ASKED);
  const isRead = (one: Answer) => one.capability === "on" && one.reading === "ok";
  const unread = asked.filter((one) => !isRead(one));
  const said = asked.find((one) => one.capability === "not_applicable") ?? unread.toSorted((a, b) => weightOf(b) - weightOf(a))[0] ?? asked[0]!;
  const missing = [...new Set(asked.flatMap((one) => one.missingPermissions ?? []))];
  const successes = byTime(asked.map((one) => one.lastSuccessAt));
  return {
    type: "coverage", itemId: item.id, target, capability: said.capability, reading: said.reading, reason: said.reason,
    ...(missing.length ? { missingPermissions: missing } : {}),
    // As old as the oldest part, and good only until the first part runs out.
    lastSuccessAt: successes.length === asked.length ? successes[0]! : null,
    lastAttemptAt: byTime(asked.map((one) => one.lastAttemptAt)).at(-1) ?? null,
    staleAfter: byTime(asked.map((one) => one.staleAfter))[0] ?? null,
  };
}

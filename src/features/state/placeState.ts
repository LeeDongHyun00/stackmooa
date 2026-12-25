import type { StatusReason } from "../../../docs/stage1/contracts/common.ts";
import type { TargetState } from "../../../docs/stage1/contracts/screen.ts";
import type { TextKey } from "../../i18n/texts.ts";

/** exposed: it works, but others can get in. undecided: read, but too little to judge. unknown: could not be read. */
export type MarkKind = "critical" | "warning" | "exposed" | "ok" | "info" | "undecided" | "unknown";
export type MarkTone = Exclude<MarkKind, "exposed">;

export interface PlaceState {
  /** Null for the users and for a place without a rule: they are not judged and get no tick. */
  mark: MarkKind | null;
  tone: MarkTone | null;
  /** Name of the state. Null only for the users. */
  word: TextKey | null;
}

/** Reasons why a value that was read could not be judged. Must fit the headline's own list (blindHeadline). */
const UNDECIDED: ReadonlySet<StatusReason | null> = new Set<StatusReason>(["requests_stopped", "no_rule", "warming_up", "not_checked_yet"]);

const COUNTED = ["few", "quiet", "requests", "requests_failed", "refused", "sign_ins_failed"];
/** Texts that say nothing more than values. Any other text may tell of trouble, so its place is not called fine. */
const PLAIN: ReadonlySet<string> = new Set([...COUNTED, ...COUNTED.map((one) => `${one}_part`), "client", "database", "first_request", "group", "probe_only", "site"].map((one) => `summary.${one}`));

const NOT_READ: ReadonlySet<string> = new Set(["summary.unavailable", "summary.place_unknown"]);

const judged = (mark: MarkTone, word: TextKey): PlaceState => ({ mark, tone: mark, word });

/**
 * State of a place or a provider as a mark and a word. The app has only this one function for it.
 * Read from the top, the first line that fits decides. What could not be checked is never called fine.
 */
export function placeState(kind: string | undefined, state: Pick<TargetState, "health" | "verdict" | "reason" | "summary"> | undefined): PlaceState {
  if (kind === "client") return { mark: null, tone: null, word: null };
  if (!state) return judged("unknown", "health.unknown");
  const { health, verdict, reason, summary } = state;
  if (health === "critical" || health === "warning") {
    // Its own check is clear: it answers as it should. What is wrong is who may ask.
    return { mark: verdict === "clear" ? "exposed" : health, tone: health, word: `health.${health}` };
  }
  if (NOT_READ.has(summary.key)) return judged("unknown", "health.unknown");
  if (verdict === "insufficient" || verdict === "learning" || (verdict === "unavailable" && UNDECIDED.has(reason))) return judged("undecided", "card.undecided");
  if (verdict === "unavailable" || health === "unknown") return judged("unknown", "health.unknown");
  if (!PLAIN.has(summary.key)) return judged("info", "health.info");
  if (verdict === "clear") return judged("ok", "health.ok");
  return { mark: null, tone: null, word: reason ? `reason.${reason}` : `verdict.${verdict}` };
}

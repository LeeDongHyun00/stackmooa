// What a place on the map says and how it looks. Knows nothing about positions.

import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import type { Speech } from "../../i18n/texts.ts";
import { type MarkKind, type MarkTone, type PlaceState, placeState } from "../state/placeState.ts";

export interface PlaceContent {
  id: string;
  kind: string;
  groupId: string | null;
  name: string;
  /** It may not exist. */
  isUnsure: boolean;
  mark: MarkKind | null;
  tone: MarkTone | null;
  word: string | null;
  summary: string;
  reason: string | null;
  /** Something worth a look, but nothing wrong */
  hasTodo: boolean;
  /** The state the clay is shown in */
  clay: ClayState;
}

export type ClayState = "ok" | "warning" | "critical" | "exposed" | "undecided" | "unknown";

/** Only these two kinds have a picture of something that stands open. */
const EXPOSABLE = new Set(["supabase.data_api", "supabase.database"]);

function clayOf(kind: string, { mark, tone }: PlaceState, isBlind: boolean): ClayState {
  if (isBlind) return "unknown";
  if (mark === "exposed") return EXPOSABLE.has(kind) ? "exposed" : tone === "warning" ? "warning" : "critical";
  return mark === null || mark === "info" ? "ok" : mark;
}

export const hasOpen = (findings: HomeSnapshot["findings"], ids: readonly string[] = []): boolean =>
  findings.some((one) => one.nature === "preventive" && one.status === "open" && one.foldedAt === null && ids.includes(one.id));

export function placesOf({ nodes, states, findings }: HomeSnapshot, isBlind: boolean, { t, say, nameOf }: Speech): PlaceContent[] {
  return nodes.filter((one) => one.presence !== "absent").map(({ id, kind, groupId, presence }) => {
    const state = states.find((one) => one.target === id);
    const shown = placeState(kind, state);
    const reason = state?.reason && t(`reason.${state.reason}`);
    const word = shown.word && t(shown.word);
    return {
      id, kind, groupId, name: nameOf(id), isUnsure: presence === "unknown", mark: shown.mark, tone: shown.tone, word,
      summary: state ? say(state.summary) : t("summary.unavailable"),
      reason: reason && shown.word !== null && reason !== word ? reason : null,
      hasTodo: shown.tone !== "critical" && shown.tone !== "warning" && hasOpen(findings, state?.findingIds),
      clay: clayOf(kind, shown, isBlind),
    };
  });
}

/** A place for the ear */
export const placeWords = ({ name, word, summary, reason, hasTodo }: PlaceContent, { t }: Speech): string => [name, word, hasTodo ? t("ui.todo") : null, summary, reason].filter(Boolean).join(", ");

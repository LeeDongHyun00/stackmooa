import type { StatusReason } from "../../../docs/stage1/contracts/common.ts";
import type { TargetState } from "../../../docs/stage1/contracts/screen.ts";
import type { TextKey } from "../../i18n/texts.ts";
import type { StateKind } from "./StateMark.tsx";

export interface PlaceState {
  /** 눈에 띄어야 하는 곳의 표시. 정상에는 붙이지 않아 null이다. */
  mark: Extract<StateKind, "critical" | "warning" | "info" | "unknown" | "undecided"> | null;
  /** 화면 읽기 프로그램이 읽을 상태의 이름. `t(word)`로 읽는다. 판단하지 않는 사용자에게는 없다. */
  word: TextKey | null;
}

/** 값은 읽었지만 판단하지 못하는 까닭. 첫 문장(H-1)의 blindHeadline과 같아야 한다. */
const UNDECIDED: ReadonlySet<StatusReason | null> = new Set<StatusReason>(["requests_stopped", "no_rule", "warming_up", "not_checked_yet"]);

/** 값만 적은 글. 여기에 없는 글에는 실패가 적혀 있을 수 있어 정상이라고 하지 않는다. */
const PLAIN: ReadonlySet<string> = new Set(["client", "database", "few", "few_part", "group", "probe_only", "quiet", "quiet_part", "requests", "requests_part", "site"].map((one) => `summary.${one}`));

/**
 * 곳(노드와 묶음)의 상태를 표시와 말로 바꾼다. 앱에 이것 하나만 둔다.
 * 위에서부터 보고 처음 걸리는 것으로 정한다. 확인하지 못한 곳을 정상이라고 하지 않는다.
 * kind는 곳의 종류이고(묶음은 undefined), state는 받지 못했으면 undefined다.
 */
export function placeState(kind: string | undefined, state: Pick<TargetState, "health" | "verdict" | "reason" | "summary"> | undefined): PlaceState {
  // 사용자는 판단하지 않는다. 문제는 그 일이 난 곳과 물길이 말한다.
  if (kind === "client") return { mark: null, word: null };
  if (!state) return { mark: "unknown", word: "health.unknown" };
  const { health, verdict, reason, summary } = state;
  if (health === "critical" || health === "warning") return { mark: health, word: `health.${health}` };
  if (summary.key === "summary.unavailable") return { mark: "unknown", word: "health.unknown" };
  if (verdict === "insufficient" || verdict === "learning" || (verdict === "unavailable" && UNDECIDED.has(reason))) return { mark: "undecided", word: "card.undecided" };
  if (verdict === "unavailable" || health === "unknown") return { mark: "unknown", word: "health.unknown" };
  if (!PLAIN.has(summary.key)) return { mark: "info", word: "health.info" };
  if (verdict === "clear") return { mark: null, word: "health.ok" };
  // 판단할 규칙이 없는 곳과 접어 둔 문제가 있는 곳
  return { mark: null, word: reason ? `reason.${reason}` : `verdict.${verdict}` };
}

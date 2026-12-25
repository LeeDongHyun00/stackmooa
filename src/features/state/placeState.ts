import type { StatusReason } from "../../../docs/stage1/contracts/common.ts";
import type { TargetState } from "../../../docs/stage1/contracts/screen.ts";
import type { TextKey } from "../../i18n/texts.ts";
import type { StateKind } from "./StateMark.tsx";

export interface PlaceState {
  /** 눈에 띄어야 하는 곳의 표시. 정상에는 붙이지 않아 null이다. */
  mark: Extract<StateKind, "critical" | "warning" | "info" | "unknown" | "undecided"> | null;
  /** 화면 읽기 프로그램이 읽을 상태의 이름. `t(word)`로 읽는다. */
  word: TextKey;
}

/** 값은 읽었지만 판단하지 못하는 까닭. 첫 문장(H-1)의 blindHeadline과 같아야 한다. */
const UNDECIDED: ReadonlySet<StatusReason | null> = new Set<StatusReason>(["requests_stopped", "no_rule", "warming_up", "not_checked_yet"]);

/** 값만 적은 글. 여기에 없는 글에는 실패가 적혀 있을 수 있어 정상이라고 하지 않는다. */
const PLAIN: ReadonlySet<string> = new Set(["client", "database", "few", "few_part", "group", "probe_only", "quiet", "quiet_part", "requests", "requests_part", "site"].map((one) => `summary.${one}`));

/** 거절이나 드문 실패의 수를 함께 적은 글. 데이터가 정상이라고 할 때에만 값만 적은 글로 본다. */
const COUNTED: ReadonlySet<string> = new Set(["refused", "refused_part", "requests_failed", "requests_failed_part", "sign_ins_failed", "sign_ins_failed_part"].map((one) => `summary.${one}`));

/**
 * 곳(노드와 묶음)의 상태를 표시와 말로 바꾼다. 앱에 이것 하나만 둔다.
 * 위에서부터 보고 처음 걸리는 것으로 정한다. 확인하지 못한 곳을 정상이라고 하지 않는다.
 */
export function placeState({ health, verdict, reason, summary }: Pick<TargetState, "health" | "verdict" | "reason" | "summary">): PlaceState {
  if (health === "critical" || health === "warning") return { mark: health, word: `health.${health}` };
  if (summary.key === "summary.unavailable") return { mark: "unknown", word: "health.unknown" };
  if (verdict === "insufficient" || verdict === "learning" || (verdict === "unavailable" && UNDECIDED.has(reason))) return { mark: "undecided", word: "card.undecided" };
  if (verdict === "unavailable" || health === "unknown") return { mark: "unknown", word: "health.unknown" };
  if (!PLAIN.has(summary.key) && !(health === "ok" && COUNTED.has(summary.key))) return { mark: "info", word: "health.info" };
  if (verdict === "clear") return { mark: null, word: "health.ok" };
  // 판단할 규칙이 없는 곳과 접어 둔 문제가 있는 곳
  return { mark: null, word: reason ? `reason.${reason}` : `verdict.${verdict}` };
}

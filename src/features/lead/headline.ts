import type { Message } from "../../../docs/stage1/contracts/common.ts";
import type { Headline } from "../../../docs/stage1/contracts/screen.ts";
import type { StateKind } from "../state/StateMark.tsx";

/** 값은 읽었지만 적어서 가리지 못한다는 문장. 나머지 unknown은 읽지 못한 것이다. */
const UNDECIDED = new Set(["headline.undecided", "headline.site_only"]);

const KINDS: Record<Exclude<Headline["tone"], "unknown">, StateKind> = { calm: "ok", change: "info", warning: "warning", critical: "critical", starting: "starting" };

/** 꺼져 있던 동안을 다 확인하지 못했다는 덧붙임. 괜찮다는 문장에도 붙어 온다. */
const UNSEEN = new Set(["headline.off_gap", "headline.off_gap_found"]);

/** 모르는 문장은 확인하지 못한 것으로 여긴다. 정상 표시는 덧붙임까지 괜찮을 때에만 붙고, 아니면 표시가 없다(null). */
export function kindOf({ tone, message, detail }: Headline): StateKind | null {
  if (tone === "calm" && detail && UNSEEN.has(detail.key)) return null;
  if (tone !== "unknown") return KINDS[tone];
  return UNDECIDED.has(message.key) ? "undecided" : "unknown";
}

const placesIn = ({ params = {} }: Message): string[] => Object.values(params).flatMap((one) => (one.type === "node" ? [one.value] : []));

/** 문장의 뜻: 위험도, 문장, 덧붙임, 곳. 숫자만 바뀐 문장은 뜻이 같다. */
export const meaningOf = ({ tone, message, detail }: Headline): string =>
  JSON.stringify([tone, ...[message, ...(detail ? [detail] : [])].map((one) => [one.key, ...placesIn(one)])]);

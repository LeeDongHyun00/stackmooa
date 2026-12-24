import type { Headline } from "../../../docs/stage1/contracts/screen.ts";
import { Mark, type Tone } from "../../design/Mark.tsx";

/** 판단하지 못한 것과 확인하지 못한 것은 다르다. 공용 표시에는 앞의 것이 없어 여기서 더한다. */
export type StateKind = Tone | "undecided" | "starting" | "closed";

const CIRCLE = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z";
/** [바탕의 모양, 안의 표시] */
const SHAPES = {
  undecided: [CIRCLE, "M7.8 12v.01M12 12v.01M16.2 12v.01"],
  starting: ["M12 3a9 9 0 1 0 9 9", "M12 7.5V12l3 2"],
  closed: [CIRCLE, "M8 12h8"],
} as const;

const isOwn = (kind: StateKind): kind is keyof typeof SHAPES => kind in SHAPES;

export function StateMark({ kind }: { kind: StateKind }) {
  if (!isOwn(kind)) return <Mark tone={kind} />;
  const [shape, sign] = SHAPES[kind];
  return (
    <svg viewBox="0 0 24 24" className={`mark lead-mark-${kind}`} aria-hidden="true">
      <path d={shape} fill="none" stroke="currentColor" strokeWidth={2} strokeLinecap="round" />
      <path d={sign} fill="none" stroke="currentColor" strokeWidth={2.4} strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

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

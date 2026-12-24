import { Mark, type Tone } from "../../design/Mark.tsx";
import "./state.css";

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
    <svg viewBox="0 0 24 24" className={`mark state-mark-${kind}`} aria-hidden="true">
      <path d={shape} fill="none" stroke="currentColor" strokeWidth={2} strokeLinecap="round" />
      <path d={sign} fill="none" stroke="currentColor" strokeWidth={2.4} strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

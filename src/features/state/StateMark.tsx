// Marks of the home screen. Every state has a shape of its own, so that colour never stands alone.

import type { MarkKind, MarkTone } from "./placeState.ts";

type Piece = [role: "body" | "cut" | "stroke" | "dashed", d: string];
const RING = "M10 2.2a7.8 7.8 0 1 0 0 15.6 7.8 7.8 0 0 0 0-15.6z";

const MARKS: Record<MarkKind, Piece[]> = {
  critical: [["body", "M6.6 1.5h6.8l5.1 5.1v6.8l-5.1 5.1H6.6l-5.1-5.1V6.6z"], ["cut", "M10 5.6v5M10 14.2v.1"]],
  warning: [["body", "M8.5 2.4a1.75 1.75 0 0 1 3 0l7 12.4a1.75 1.75 0 0 1-1.5 2.6H3a1.75 1.75 0 0 1-1.5-2.6z"], ["cut", "M10 6.9v4.2M10 14.3v.1"]],
  // An open padlock
  exposed: [["stroke", "M6.8 9V6.2A3.2 3.2 0 0 1 13 5.1"], ["body", "M5.5 8.5h9a1.8 1.8 0 0 1 1.8 1.8v6a1.8 1.8 0 0 1-1.8 1.8h-9a1.8 1.8 0 0 1-1.8-1.8v-6a1.8 1.8 0 0 1 1.8-1.8z"], ["cut", "M10 12v2.5"]],
  ok: [["body", "M10 1.2a8.8 8.8 0 1 0 0 17.6 8.8 8.8 0 0 0 0-17.6z"], ["cut", "m6 10.3 2.8 2.8 5.2-6"]],
  info: [["body", "M10 6a4 4 0 1 0 0 8 4 4 0 0 0 0-8z"]],
  undecided: [["dashed", RING], ["stroke", "M7 10h6"]],
  unknown: [["stroke", RING], ["stroke", "M7.7 8.2a2.3 2.3 0 1 1 3.5 2c-.8.5-1.2.9-1.2 1.7M10 14.3h.01"]],
};

interface StateMarkProps {
  mark: MarkKind;
  tone?: MarkTone | null;
  size?: number;
  /** What it means, where no word beside it says so */
  label?: string;
}

export function StateMark({ mark, tone, size = 18, label }: StateMarkProps) {
  return (
    <svg viewBox="0 0 20 20" width={size} height={size} className="state-mark" data-mark={mark} data-tone={tone ?? (mark === "exposed" ? "critical" : mark)} {...(label ? { role: "img", "aria-label": label } : { "aria-hidden": true })}>
      {MARKS[mark].map(([role, d]) => <path key={d} className={`mark-${role}`} d={d} />)}
    </svg>
  );
}

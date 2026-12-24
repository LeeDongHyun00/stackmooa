// 상태 표시. 모양이 저마다 달라 색을 못 가려도 구분된다(07-design.md 4장).

export type Tone = "ok" | "info" | "warning" | "critical" | "unknown";

/** [바탕의 모양, 안의 표시] */
const SHAPES: Record<Tone, [string, string]> = {
  ok: ["M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z", "m8 12.2 2.8 2.8L16.2 9.4"],
  info: ["M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z", "M12 11v5.5M12 7.6v.2"],
  warning: ["M12 3.2 22 20.5H2Z", "M12 9.5v5M12 17.3v.2"],
  critical: ["M8 2.8h8L21.2 8v8L16 21.2H8L2.8 16V8Z", "M12 7v6.2M12 16.6v.2"],
  unknown: ["M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z", "M9.6 9.4a2.5 2.5 0 1 1 3.4 2.4c-.7.3-1 .8-1 1.6M12 16.7v.2"],
};

/** 옆의 글이 같은 뜻을 말하므로 스크린리더에는 숨긴다. */
export function Mark({ tone }: { tone: Tone }) {
  const [shape, sign] = SHAPES[tone];
  const isHollow = tone === "unknown";
  return (
    <svg viewBox="0 0 24 24" className={`mark mark-${tone}`} aria-hidden="true">
      <path d={shape} fill={isHollow ? "var(--surface)" : "currentColor"} stroke="currentColor" strokeWidth={isHollow ? 2 : 0} strokeDasharray={isHollow ? "3 2.4" : undefined} />
      <path d={sign} fill="none" stroke={isHollow ? "currentColor" : "var(--surface)"} strokeWidth={2.2} strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

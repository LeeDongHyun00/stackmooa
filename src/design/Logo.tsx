import type { Ref } from "react";
import { LOGO } from "./logo-paths.ts";

/** 심볼 "얹힌 o". 떠오른 o, 받침돌의 순서다. 48px보다 크면 isLarge를 쓴다. */
export function Symbol({ isLarge = false, ref }: { isLarge?: boolean; ref?: Ref<SVGSVGElement> }) {
  const { size, paths } = isLarge ? LOGO.large : LOGO.small;
  return (
    <svg ref={ref} viewBox={`0 0 ${size} ${size}`} className="symbol" aria-hidden="true">
      {paths.map((d) => <path key={d} d={d} fill="currentColor" />)}
    </svg>
  );
}

/** 글자 로고. 폭이 200px 이상이면 isLarge를 쓴다. */
export function Logotype({ isLarge = false, ref }: { isLarge?: boolean; ref?: Ref<SVGSVGElement> }) {
  const { viewBox, paths } = isLarge ? LOGO.word : LOGO.wordSmall;
  return (
    <svg ref={ref} viewBox={viewBox} className="logotype" role="img" aria-label="StackMooa">
      {paths.map(({ x, d }) => <path key={x} d={d} transform={`translate(${x} 0)`} fill="currentColor" />)}
    </svg>
  );
}

export function Wordmark() {
  return <span className="wordmark"><Symbol /><Logotype /></span>;
}

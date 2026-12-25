// 앱의 화면에만 쓰는 문구. 시안(HTML)에는 넣지 않는다. 넣으면 앱의 문구를 더할 때마다 시안을 모두 다시 만들어야 한다.

import type { Texts } from "./format.ts";

const APP_PREFIXES = ["card.", "flow.", "home.", "node_card.", "play.", "preview.", "today."];

export function withoutAppTexts(texts: Texts): Texts {
  return Object.fromEntries(Object.entries(texts).filter(([key]) => !APP_PREFIXES.some((prefix) => key.startsWith(prefix))));
}

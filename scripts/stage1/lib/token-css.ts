// design/tokens.json을 CSS 변수로 바꾼다. 시안(build-design.ts)과 앱(vite.config.ts)이 함께 쓴다.

export type Values = Record<string, string>;
type Sized<Name extends string> = Record<Name | `${Name}-narrow` | `${Name}-wide`, Values>;
export interface Tokens extends Sized<"font">, Sized<"layout"> { color: { light: Values; dark: Values }; space: Values; radius: Values; tracking: Values; feature: Values; motion: Values }

/** 창 폭이 바뀌는 자리(px). 이 값보다 좁으면 narrow, 넓으면 wide다. */
const NARROW_BELOW = 1100;
const WIDE_FROM = 1500;

export function tokenCss(tokens: Tokens): string {
  const list = (values: Values, prefix = ""): string => Object.entries(values).map(([name, value]) => `--${prefix}${name}: ${value};`).join(" ");
  const shared = [list(tokens.space, "space-"), list(tokens.radius, "radius-"), list(tokens.font, "font-"), list(tokens.tracking, "tracking-"), list(tokens.feature, "feature-"), list(tokens.layout, "layout-"), list(tokens.motion, "motion-")].join(" ");
  const sized = (font: Values, layout: Values): string => `:root { ${list(font, "font-")} ${list(layout, "layout-")} }`;
  return `:root { ${shared} ${list(tokens.color.light)} }
html[data-theme="dark"] { ${list(tokens.color.dark)} }
@media (max-width: ${NARROW_BELOW - 1}px) { ${sized(tokens["font-narrow"], tokens["layout-narrow"])} }
@media (min-width: ${WIDE_FROM}px) { ${sized(tokens["font-wide"], tokens["layout-wide"])} }`;
}

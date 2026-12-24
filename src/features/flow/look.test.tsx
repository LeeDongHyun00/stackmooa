// 돌의 두께와 물길의 바닥: 사용자가 고른 모습이 뜻을 흐리지 않는지 본다.
import { readFileSync } from "node:fs";
import { render } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import tokens from "../../../docs/stage1/design/tokens.json";
import { speechFor } from "../../i18n/texts.ts";
import { homeOf, stepOf } from "../../test/home.ts";
import { FlowMap } from "./FlowMap.tsx";
import { BED_SIDE, STONE_SIDE } from "./layout.ts";
import { mapOf } from "./map.ts";

const css = readFileSync("src/features/flow/flow.css", "utf8");
const ruleOf = (selector: string, from = css): string => from.split("\n").map((line) => line.trim()).find((line) => line.startsWith(`${selector} {`)) ?? "";
const calm = homeOf(stepOf("normal", 0));
const site = calm.nodes.find(({ kind }) => kind === "vercel.site")!.id;
const lost = { ...calm, states: calm.states.map((state) => (state.target === site ? { ...state, health: "unknown" as const } : state)) };

type Rgb = readonly number[];
const channels = (hex: string): Rgb => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));
const alphaOf = (hex: string): number => (hex.length === 9 ? parseInt(hex.slice(7), 16) / 255 : 1);
const over = (top: string, back: Rgb, alpha = alphaOf(top)): Rgb => channels(top).map((value, i) => value * alpha + back[i]! * (1 - alpha));
const light = (color: Rgb): number => color.map((value) => value / 255).map((value) => (value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4)).reduce((sum, value, i) => sum + value * [0.2126, 0.7152, 0.0722][i]!, 0);
const contrast = (a: Rgb, b: Rgb): number => (Math.max(light(a), light(b)) + 0.05) / (Math.min(light(a), light(b)) + 0.05);

describe("점토로 만든 물길", () => {
  test.each(["light", "dark"] as const)("%s: 물길 위에서도 길, 점, 실패가 3:1 이상으로 보이고, 테두리는 길보다 옅다", (theme) => {
    const color: Record<string, string> = tokens.color[theme];
    const bed = channels(color["bed"]!);
    for (const top of ["route", "water", "critical"]) expect(contrast(over(color[top]!, bed), bed), top).toBeGreaterThanOrEqual(3);
    const board = channels(color["board"]!);
    for (const back of [board, over(color["zone"]!, board)]) expect(contrast(channels(color["bed-rim"]!), back)).toBeLessThan(contrast(over(color["route"]!, bed), bed) / 1.5);
  });

  test("옆면, 테두리, 윗면을 이 순서로 모두 깐 뒤에 길을 그린다", () => {
    const { container } = render(<FlowMap snapshot={calm} picked={null} onPick={() => undefined} />);
    const [first, ...rest] = container.querySelector(".flow-routes")!.children;
    expect(rest.every((one) => one.classList.contains("flow-route"))).toBe(true);
    expect([...first!.children].map((one) => one.getAttribute("class"))).toEqual(["flow-bed-side", "flow-bed-rim", "flow-bed-bed"]);
    for (const part of first!.children) {
      expect(part.querySelectorAll("path")).toHaveLength(rest.length);
      // 돌 밑으로 밀어 넣은 둥근 끝이 물길마다 둘씩 있다.
      expect(part.querySelectorAll("circle")).toHaveLength(rest.length * 2);
    }
  });

  test("옆면은 글자가 피하는 높이와 같고, 고대비에서는 길로 읽히지 않게 지운다", () => {
    expect(ruleOf(".flow-bed-side")).toContain(`translateY(${BED_SIDE}px)`);
    expect(ruleOf(".flow-beds", css.slice(css.indexOf("forced-colors")))).toContain("display: none");
  });
});

describe("돌의 두께", () => {
  test("확인하지 못한 돌에는 두께가 없고, 속으로 바닥의 끝이 비치지 않는다", () => {
    expect(ruleOf('.flow-stone[data-health="unknown"]')).toContain("box-shadow: none");
    const capsOf = (home: typeof calm): number => mapOf(home, 784, 598, speechFor("ko")).routes.flatMap(({ caps }) => caps).length;
    const touching = calm.edges.filter(({ from, to }) => from === site || to === site).length;
    expect(touching).toBeGreaterThan(0);
    expect(capsOf(calm) - capsOf(lost)).toBe(touching);
  });

  test("옆면은 상태의 색을 쓰지 않고, 글자가 피하는 높이와 같다", () => {
    expect(ruleOf(".flow-stone")).toContain(`--flow-side: 0 ${STONE_SIDE}px 0 var(--stone-side)`);
    expect(css.match(/--flow-side:/g)).toHaveLength(1);
    expect(css.split("\n").filter((line) => line.startsWith(".flow-stone") && line.includes("box-shadow:")).map((line) => line.split(" {")[0])).toEqual([".flow-stone", '.flow-stone[data-health="unknown"]']);
    for (const color of [tokens.color.light, tokens.color.dark]) expect([color.info, color.warning, color.critical, color.unknown]).not.toContain(color["stone-side"]);
  });
});

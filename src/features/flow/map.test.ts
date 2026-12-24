import { describe, expect, test } from "vitest";
import type { TargetState } from "../../../docs/stage1/contracts/screen.ts";
import { speechFor, withNames } from "../../i18n/texts.ts";
import { DEMOS, homeOf, stepOf } from "../../test/home.ts";
import { placeState } from "../state/placeState.ts";
import { mapOf, volumeText, waysOf } from "./map.ts";

const speech = speechFor("ko");
const steps = DEMOS.flatMap((demo) => demo.steps.map((step, i) => ({ name: `${demo.id} ${i + 1}`, home: homeOf(step) })));
const calm = homeOf(stepOf("normal", 0));
const kindOf = ({ nodes }: typeof calm, target: string): string | undefined => nodes.find(({ id }) => id === target)?.kind;

describe("선의 색과 돌의 글 (1-3)", () => {
  test.each(steps)("$name: 빨간 선의 어느 끝도 문제 없다고 말하지 않고, 어느 한쪽은 표시를 단다", ({ home }) => {
    const { routes, volumes } = mapOf(home, 784, 598, speech);
    const failing = waysOf(home).filter(({ flow }) => flow.failing);
    expect(routes.filter((route) => route.flow.failing).map((route) => route.id)).toEqual(failing.map(({ edge }) => edge.id));
    expect(volumes.filter((one) => one.isFailing).every((one) => failing.some(({ edge }) => edge.id === one.edge))).toBe(true);
    const stateOf = (id: string): TargetState => home.states.find((one) => one.target === id)!;
    for (const { from, to } of failing) for (const { id } of [from, to]) expect(speech.say(stateOf(id).summary)).not.toContain("문제 없어요");
    if (failing.length > 0) expect(failing.some(({ from, to }) => [from, to].some(({ id }) => placeState(kindOf(home, id), stateOf(id)).mark !== null))).toBe(true);
  });

  // 돌의 글은 1시간, 선은 5분의 값이라 실패가 멎으면 선만 먼저 돌아온다.
  test.each(steps)("$name: 실패를 적은 돌에는 표시가 있다", ({ home }) => {
    for (const one of home.states.filter(({ summary }) => summary.key === "summary.failed")) expect(placeState(kindOf(home, one.target), one).mark).not.toBeNull();
  });
});

describe("돌의 모습", () => {
  test.each(steps)("$name: 표시와 말이 앱에 하나뿐인 기준과 같다", ({ home }) => {
    for (const { id, kind, look, label } of mapOf(home, 784, 598, speech).stones) {
      const { mark, word } = placeState(kind, home.states.find(({ target }) => target === id)!);
      expect(look.mark).toBe(mark);
      expect(label.startsWith(word ? `${speech.nameOf(id)}, ${speech.t(word)}` : `${speech.nameOf(id)}. `), label).toBe(true);
    }
  });

  test("읽지 못했거나 판단하지 못한 곳은 정상이라고 하지 않는다", () => {
    const labelsOf = (demo: string, step: number): string[] => mapOf(homeOf(stepOf(demo, step)), 784, 598, speech).stones.map(({ label }) => label);
    expect(labelsOf("lost-connection", 2).filter((label) => label.includes("확인 불가")).length).toBeGreaterThan(4);
    expect(labelsOf("few-requests", 0).filter((label) => label.includes("아직 판단하지 못함")).length).toBeGreaterThan(1);
    for (const { home } of steps) for (const { id, label } of mapOf(home, 784, 598, speech).stones) if (home.states.find(({ target }) => target === id)!.verdict !== "clear") expect(label).not.toContain(", 정상.");
  });

  test("미리 챙길 일의 점은 표시가 그 일을 말하지 않을 때만 단다", () => {
    const [finding] = homeOf(stepOf("pause-risk", 0)).findings;
    const lookWith = (change: Partial<TargetState>) => mapOf({ ...calm, findings: [finding!], states: calm.states.map((state) => ({ ...state, ...change, findingIds: [finding!.id] })) }, 784, 598, speech).stones.find(({ kind }) => kind !== "client")!.look;
    expect(lookWith({ health: "unknown", verdict: "insufficient" })).toEqual({ mark: "undecided", hasTodo: true });
    expect(lookWith({ health: "unknown", verdict: "unavailable", reason: "timeout" })).toEqual({ mark: "unknown", hasTodo: true });
    expect(lookWith({ health: "warning" })).toEqual({ mark: "warning", hasTodo: false });
  });

  test("사용자의 돌에는 위험하다고 와도 표시도, 점도, 상태의 말도 없다", () => {
    const [finding] = homeOf(stepOf("pause-risk", 0)).findings;
    const states = calm.states.map((state): TargetState => ({ ...state, health: "critical", findingIds: [finding!.id] }));
    for (const home of [{ ...calm, findings: [finding!], states }, { ...calm, states: [] }]) {
      const { look, label } = mapOf(home, 784, 598, withNames(speech, calm.nodes)).stones.find(({ kind }) => kind === "client")!;
      expect(look).toEqual({ mark: null, hasTodo: false });
      expect(label).toMatch(/^사용자(\.|$)/);
      expect(label).not.toMatch(/위험|확인 불가|미리 챙길 일/);
    }
  });

  test("접어 둔 일은 점도 달지 않고 읽지도 않는다", () => {
    const home = homeOf(stepOf("pause-risk", 0));
    const todosOf = (snapshot: typeof home): string[] => mapOf(snapshot, 784, 598, speech).stones.filter(({ look, label }) => look.hasTodo || label.includes("미리 챙길 일")).map(({ id }) => id);
    expect(todosOf(home)).not.toEqual([]);
    expect(todosOf({ ...home, findings: home.findings.map((finding) => ({ ...finding, foldedAt: home.asOf })) })).toEqual([]);
  });

  test("상태를 받지 못한 돌은 확인 불가다", () => {
    const { stones } = mapOf({ ...calm, states: [] }, 784, 598, withNames(speech, calm.nodes));
    for (const { kind, label, look } of stones) if (kind !== "client") expect([label.endsWith(", 확인 불가"), look.mark]).toEqual([true, "unknown"]);
  });
});

describe("물길의 뜻", () => {
  test("점선은 짐작한 연결뿐이다", () => {
    const assumed = calm.edges.filter((edge) => edge.evidence === "assumed").map((edge) => edge.id);
    expect(mapOf(calm, 784, 598, speech).routes.filter((route) => route.isAssumed).map((route) => route.id)).toEqual(assumed);
  });

  test("추정한 수는 추정이라고, 모르는 수는 모른다고 쓴다", () => {
    const flow = calm.flows.find((one) => one.basis === "estimated")!;
    expect(volumeText(flow, speech)).toMatch(/추정/);
    expect(volumeText({ ...flow, perMinute: null, basis: "unknown" }, speech)).toBe("요청 수 모름");
  });

  test("흐름을 받지 못한 길은 모르는 길이다", () => {
    expect(waysOf({ ...calm, flows: [] }).every(({ flow }) => flow.perMinute === null && flow.basis === "unknown")).toBe(true);
  });
});

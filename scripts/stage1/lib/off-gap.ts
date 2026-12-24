// 앱이 꺼져 있던 동안을 되짚는다(1-6). 채워 온 지난 기록으로 1분마다 규칙을 다시 돌려, 그사이 생겼다 끝난 문제를 찾는다.

import type { Rule } from "../../../docs/stage1/contracts/rules.ts";
import type { OffGap } from "../../../docs/stage1/contracts/screen.ts";
import { tick, visibleFindings, type EngineInput, type EngineState } from "./engine.ts";
import { readKnown, seconds } from "./world.ts";

/** 구간의 이만큼도 읽지 못했으면 되짚지 못한 곳으로 적는다. */
const MIN_SEEN = 0.8;
/** 되짚을 때 값이 있어야 하는 지표. 대상의 종류마다 하나다. */
const WATCHED: Record<string, string> = {
  "vercel.site": "probe.ok", "vercel.functions": "http.requests", "supabase.data_api": "http.requests", "supabase.auth": "http.requests",
  "supabase.storage": "http.requests", "supabase.edge_functions": "http.requests", "supabase.database": "db.errors",
};

function unseenIn(input: EngineInput, from: number, to: number): string[] {
  return input.world.topology.nodes.filter((node) => node.presence === "present" && WATCHED[node.kind]).filter((node) =>
    readKnown(input.world, input.vocabulary, { metric: WATCHED[node.kind]!, target: node.id }, from, to).knownSec < (to - from) * MIN_SEEN).map((node) => node.id);
}

const readsMetric = (rule: Rule): boolean => Object.values(rule.values).some((value) => "metric" in value || "shareBefore" in value);

/** 지금 읽을 수 있는지를 보는 규칙(a-6). 꺼져 있던 동안에는 읽지 않았으므로 되짚지 않고, 켠 뒤의 첫 판단이 연다. */
const readsCoverage = (rule: Rule): boolean => Object.values(rule.values).some((value) => "coverage" in value);

/**
 * 지표 없이 상태나 목록만 보는 규칙(DNS, 읽기 전용, 점검 결과)은 꺼져 있던 동안 새로 읽은 것만 믿는다.
 * 꺼지기 전에 한 번 읽은 값이 밤새 그대로였다고 하면 없던 문제를 지어내게 된다.
 * 지표도 함께 보는 규칙은 그대로 둔다. 요금제 같은 사실을 빼면 지난 지표로 판단할 수 있는 것까지 못 한다.
 */
function replay(input: EngineInput, state: EngineState, from: number, now: number): EngineState {
  const { facts, objects } = input.world;
  const fresh = { ...input.world, facts: facts.filter((one) => seconds(one.at) > from), objects: objects.filter((one) => seconds(one.asOf) > from) };
  const skipped = input.rules.filter(readsCoverage);
  const onMetrics = input.rules.filter((rule) => !readsCoverage(rule) && readsMetric(rule));
  const onlyFacts = input.rules.filter((rule) => !readsCoverage(rule) && !readsMetric(rule));
  const isOf = (rules: Rule[]) => ([id]: [string, unknown]): boolean => rules.some((rule) => rule.id === id.split("|")[0]);
  const stateOf = (rules: Rule[]): EngineState => Object.fromEntries(Object.entries(state).filter(isOf(rules)));
  // 업데이트로 없어진 규칙의 문제는 tick이 닫게 넘긴다.
  const retired = Object.fromEntries(Object.entries(state).filter((entry) => !isOf(input.rules)(entry)));
  return {
    ...stateOf(skipped),
    ...tick({ ...input, rules: onMetrics }, stateOf(onMetrics), now),
    ...tick({ ...input, world: fresh, rules: onlyFacts }, { ...retired, ...stateOf(onlyFacts) }, now),
  };
}

/**
 * input.world에는 채워 온 기록이 들어 있어야 한다. 돌려준 state로 지금부터의 판단을 이어 간다.
 * 끝난 문제는 알리지 않는다. 아직 이어지는 문제는 state에 열린 채 남아 평소처럼 알린다.
 */
export function lookBack(input: EngineInput, before: EngineState, from: number, to: number): { gap: OffGap; state: EngineState } {
  // 읽을 수 있었는지는 지금의 상태로 본다. 약속한 때(staleAfter)는 앱이 꺼져 있던 동안에는 뜻이 없다.
  const world = { ...input.world, coverage: input.world.coverage.map((row) => ({ ...row, staleAfter: null })) };
  const engine = { ...input, world };
  let state = before;
  const ended = new Map<string, OffGap["findings"][number]>();
  for (let now = from + 60; now <= to; now += 60) {
    state = replay(engine, state, from, now);
    for (const finding of visibleFindings(engine, state)) {
      const isMine = finding.status === "resolved" && seconds(finding.resolvedAt!) > from;
      if (isMine) ended.set(`${finding.id}|${finding.startedAt}`, finding);
    }
  }
  // 닫혔다 다시 열려 지금도 이어지는 것은 "끝난 일"이 아니다.
  const isStillOpen = (id: string, startedAt: string) => state[id]?.finding?.status === "open" && state[id]?.finding?.startedAt === startedAt;
  const findings = [...ended.values()].filter((one) => !isStillOpen(one.id, one.startedAt));
  const unseen = unseenIn(input, from, to);
  return { gap: { from: iso(from), to: iso(to), backfill: unseen.length ? "partial" : "done", findings, unseen }, state };
}

const iso = (time: number): string => new Date(time * 1000).toISOString().replace(".000Z", "Z");

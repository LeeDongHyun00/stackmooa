// 데모 시나리오의 자료를 규칙 엔진에 넣어 단계마다 화면에 보일 답을 만든다.
// make-demo.ts는 이 답을 파일에 적고, validate.ts는 파일에 적힌 답과 다시 비교한다.

import type { DemoScenario, DemoStep } from "../../../docs/stage1/contracts/demo.ts";
import type { Finding, Glance, Headline, TargetState, TimelineEntry } from "../../../docs/stage1/contracts/screen.ts";
import { cardOf } from "./card.ts";
import type { Answers } from "./conditions.ts";
import { tick, visibleFindings, type EngineInput, type EngineState } from "./engine.ts";
import { flowOf } from "./flow.ts";
import { glanceOf } from "./glance.ts";
import { headlineOf, statesOf } from "./home.ts";
import type { Design } from "./load.ts";
import { monitorOf } from "./monitor.ts";
import { NO_PAST, rememberPast, type Past } from "./past.ts";
import { atItsWorst, remember, type Steps } from "./steps.ts";
import { timelineOf } from "./timeline.ts";
import { touchedOf } from "./touched.ts";
import { rememberUnread, unreadEntries, type Unread } from "./unread.ts";
import { addItems, EMPTY, expireCoverage, seconds, type World } from "./world.ts";

const TICK_SEC = 60;
const DAY_SEC = 86400;
/** The demo shop is in Korea. The app takes the time zone of the PC. */
const UTC_OFFSET_SEC = 9 * 3600;
export const dayStartOf = (now: number): number => Math.floor((now + UTC_OFFSET_SEC) / DAY_SEC) * DAY_SEC - UTC_OFFSET_SEC;
/** 첫 단계의 자료는 이미 몇 분 지켜본 상태에서 시작한다. */
const WARM_UP_SEC = 600;

/** What people did comes from another log and not from the rules, so the engine has no answer to it. */
export type Expected = Omit<DemoStep["expected"], "life">;
export type GivenStep = Omit<DemoStep, "expected">;

/** 한 단계의 자료를 모두 넣고 그 시각까지 돌린 뒤의 엔진 */
export interface Moment { design: Design; world: World; state: EngineState; steps: Steps; past: Past; outages: Unread[]; answers: Answers; now: number }

/** 사용자가 누르면 달라지는 칸 */
export interface Shown { headline: Headline; states: TargetState[]; findings: Finding[]; timeline: TimelineEntry[]; glance: Glance }

export const engineOf = ({ design, world, answers }: Moment): EngineInput =>
  ({ world, vocabulary: design.vocabulary, texts: design.texts.ko, rules: design.rules, answers });

export function shownAt(moment: Moment): Shown {
  const { design, world, state, steps, past, outages, now } = moment;
  const input = { ...engineOf(moment), registry: design.registry, now, dayStart: dayStartOf(now) };
  const findings = visibleFindings(input, state).map((finding) => atItsWorst(finding, steps));
  const states = statesOf(input, findings, state);
  const headline = headlineOf(input, findings, states);
  const glance = glanceOf(input, states, findings, headline);
  return { headline, states, findings, glance, timeline: timelineOf(world, findings, now, { steps, past, unread: unreadEntries({ ...input, world: expireCoverage(world, now) }, outages) }) };
}

/** 다음 단계의 자료를 더하고 1분씩 돌린다. */
export function advanceTo(before: Moment, { ingest, asOf }: GivenStep): Moment {
  const after = { ...before, world: addItems(before.world, ingest), now: seconds(asOf) };
  const engine = engineOf(after);
  let { state, steps, past } = before;
  for (let time = before.now + TICK_SEC; time <= after.now; time += TICK_SEC) {
    state = tick(engine, state, time);
    past = rememberPast(past, steps, state, visibleFindings({ ...engine, world: expireCoverage(engine.world, time) }, state));
    steps = remember(steps, state);
  }
  const outages = rememberUnread(before.outages, { ...engine, registry: after.design.registry, world: expireCoverage(after.world, after.now), now: after.now });
  return { ...after, state, steps, past, outages };
}

/** 단계마다의 엔진 */
export function momentsOf(steps: GivenStep[], design: Design): Moment[] {
  let moment: Moment = { design, world: EMPTY, state: {}, steps: {}, past: NO_PAST, outages: [], answers: {}, now: seconds(steps[0]!.asOf) - WARM_UP_SEC };
  return steps.map((step) => (moment = advanceTo(moment, step)));
}

function expectedAt(moment: Moment): Expected {
  const { design, state, now } = moment;
  const input = { ...engineOf(moment), registry: design.registry, now, world: expireCoverage(moment.world, now) };
  const { groups, nodes, edges } = input.world.topology;
  const shown = shownAt(moment);
  return {
    groups, nodes, edges, flows: edges.map((edge) => flowOf(input, edge, shown.states, shown.findings)), monitor: monitorOf(input), ...shown,
    touched: touchedOf(moment), details: shown.states.map(({ target }) => cardOf(input, state, target)),
  };
}

export const replay = (steps: GivenStep[], design: Design): Expected[] => momentsOf(steps, design).map(expectedAt);

/** 파일에 적힌 정답과 엔진의 답이 다른 단계를 알려 준다. */
export function compareWithEngine(scenario: DemoScenario, design: Design): string[] {
  const answers = replay(scenario.steps, design);
  return scenario.steps.flatMap((step, i) => {
    const fields = Object.keys(answers[i]!) as (keyof Expected)[];
    return fields.filter((field) => JSON.stringify(step.expected[field]) !== JSON.stringify(answers[i]![field]))
      .map((field) => `demo/${scenario.id}.json 단계 ${i + 1}: ${field}가 규칙 엔진의 답과 다르다`);
  });
}

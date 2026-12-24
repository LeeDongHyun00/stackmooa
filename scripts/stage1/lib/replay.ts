// 데모 시나리오의 자료를 규칙 엔진에 넣어 단계마다 화면에 보일 답을 만든다.
// make-demo.ts는 이 답을 파일에 적고, validate.ts는 파일에 적힌 답과 다시 비교한다.

import type { DemoScenario, DemoStep } from "../../../docs/stage1/contracts/demo.ts";
import { tick, visibleFindings, type EngineState } from "./engine.ts";
import { flowOf, headlineOf, statesOf } from "./home.ts";
import type { Design } from "./load.ts";
import { addItems, EMPTY, seconds } from "./world.ts";

const TICK_SEC = 60;
/** 첫 단계의 자료는 이미 몇 분 지켜본 상태에서 시작한다. */
const WARM_UP_SEC = 600;

export type Expected = DemoStep["expected"];

export function replay(steps: Omit<DemoStep, "expected">[], design: Design): Expected[] {
  let world = EMPTY;
  let state: EngineState = {};
  let from = seconds(steps[0]!.asOf) - WARM_UP_SEC;
  return steps.map((step) => {
    world = addItems(world, step.ingest);
    const engine = { world, vocabulary: design.vocabulary, texts: design.texts.ko, rules: design.rules };
    const now = seconds(step.asOf);
    for (let time = from + TICK_SEC; time <= now; time += TICK_SEC) state = tick(engine, state, time);
    from = now;
    const input = { ...engine, registry: design.registry, now };
    const findings = visibleFindings(engine, state);
    const states = statesOf(input, findings, state);
    return { headline: headlineOf(input, findings, states), flows: world.topology.edges.map((edge) => flowOf(input, edge)), states, findings };
  });
}

/** 파일에 적힌 정답과 엔진의 답이 다른 단계를 알려 준다. */
export function compareWithEngine(scenario: DemoScenario, design: Design): string[] {
  const answers = replay(scenario.steps, design);
  return scenario.steps.flatMap((step, i) => {
    const fields = Object.keys(answers[i]!) as (keyof Expected)[];
    return fields.filter((field) => JSON.stringify(step.expected[field]) !== JSON.stringify(answers[i]![field]))
      .map((field) => `demo/${scenario.id}.json 단계 ${i + 1}: ${field}가 규칙 엔진의 답과 다르다`);
  });
}

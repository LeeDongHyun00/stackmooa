// Writes a scenario as a file. make-demo.ts and make-fixtures.ts use it.

import type { DemoScenario } from "../../../docs/stage1/contracts/demo.ts";
import type { Expected } from "./replay.ts";

/** 자료 한 건을 한 줄에 적는다. 사람이 비교하기 쉽고 파일도 작다. */
export function printScenario(scenario: DemoScenario): string {
  const { steps, ...head } = scenario;
  const line = (value: unknown) => JSON.stringify(value);
  const list = (items: unknown[]) => (items.length ? `[\n${items.map((item) => `        ${line(item)}`).join(",\n")}\n      ]` : "[]");
  // 칸의 이름을 여기에 적지 않는다. 적으면 계약에 칸을 더했을 때 파일에서 조용히 빠진다.
  const answer = (expected: Expected) => Object.entries(expected).map(([name, value]) => `      ${line(name)}: ${Array.isArray(value) ? list(value) : line(value)}`).join(",\n");
  const body = steps.map(({ ingest, expected, ...step }) => [
    "    {", ...Object.entries(step).map(([name, value]) => `      ${line(name)}: ${line(value)},`), `      "ingest": ${list(ingest)},`,
    `      "expected": {`, answer(expected), "      }", "    }",
  ].join("\n"));
  return `{\n${Object.entries(head).map(([name, value]) => `  ${line(name)}: ${line(value)},`).join("\n")}\n  "steps": [\n${body.join(",\n")}\n  ]\n}\n`;
}

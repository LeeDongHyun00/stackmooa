// 무작위 상황 800개에서 거짓 안심과 거짓 알림을 센다(PRD 10장 1.5단계 기준 ①). 자료를 늦게 받는 상황 200개도 따로 본다. lib/random-check.ts를 본다.
// 씨앗을 고정해 늘 같은 결과가 나온다. 엔진을 고칠 때는 random.ts로 새 씨앗도 본다. Rust 엔진도 같은 상황에서 분마다 같은 답을 내야 한다.

import assert from "node:assert/strict";
import { test, type TestContext } from "node:test";
import { COUNTED_ONLY, RULES, type Report, type RuleName } from "./lib/random-check.ts";
import { healthyShares, runScenes, tally } from "./lib/random-run.ts";

const EACH = 200;
interface Limit { scenes: number; minutes: number }
const NONE: Limit = { scenes: 0, minutes: 0 };
/** 요청이 적으면 성공이 우연히 이어져 0이 되지 않는 것. 나머지는 하나도 봐주지 않는다. */
const IN_ALL: Partial<Record<RuleName, Limit>> = { clash: { scenes: 10, minutes: 90 }, server: { scenes: 2, minutes: 20 }, client: { scenes: 2, minutes: 20 } };
/** 거짓 안심을 줄이려고 멀쩡한 곳까지 모르겠다고 하면 안 된다. */
const LEAST_CALM = 0.94;

/** 이만큼은 실제로 볼 일이 있어야 한다. 규칙이나 문구의 이름이 바뀌어 아무것도 보지 않게 되면 떨어진다. */
const LEAST_WATCHED = 1;
/** 하나뿐인 실패가 끝난 뒤 안심시키는 말이 돌아오기까지. 어느 상황에서나 돌아온다. */
const MOST_BACK_MINUTES = 300;

const RUN: Report[] = [];

function assertKept(reports: Report[], t: TestContext): void {
  for (const rule of Object.keys(RULES) as RuleName[]) {
    const { watched, broken, minutes, examples } = tally(reports, rule);
    t.diagnostic(`${RULES[rule]}: ${watched}개 가운데 ${broken}개, ${minutes}분`);
    const most = IN_ALL[rule] ?? NONE;
    assert.ok(COUNTED_ONLY.includes(rule) || (broken <= most.scenes && minutes <= most.minutes), [RULES[rule], ...examples].join("\n"));
  }
}

for (const first of [30001, 30201, 30401, 30601]) {
  test(`1-3 무작위 상황에서 실패를 두고 안심시키지 않는다(씨앗 ${first}부터 ${EACH}개)`, async (t) => {
    const reports = await runScenes(first, EACH);
    RUN.push(...reports);
    assertKept(reports, t);
  });
}

test("1-3 무작위 상황 800개를 모두 합쳐도 상한을 넘지 않고, 멀쩡하면 괜찮다고 한다", (t) => {
  assert.equal(RUN.length, 4 * EACH);
  assertKept(RUN, t);
  for (const rule of (Object.keys(RULES) as RuleName[]).filter((one) => !COUNTED_ONLY.includes(one))) assert.ok(tally(RUN, rule).watched >= LEAST_WATCHED, `${RULES[rule]}: 볼 일이 없었다`);
  const back = RUN.flatMap((one) => one.backAfter ?? []);
  t.diagnostic(`가장 늦은 "괜찮아요" 복귀: ${back.length}개 가운데 ${Math.max(...back)}분`);
  assert.ok(back.length > 0 && Math.max(...back) <= MOST_BACK_MINUTES);
  const calm = healthyShares(RUN).find(([key]) => key === "headline.calm")?.[1] ?? 0;
  t.diagnostic(`멀쩡한 상황에서 "지금은 괜찮아요": ${(calm * 100).toFixed(1)}%`);
  assert.ok(calm >= LEAST_CALM);
});

test("1-3 창을 숨겨 자료를 늦게 받는 무작위 상황에서도 안심시키지 않는다", async (t) => assertKept(await runScenes(31001, EACH, true), t));

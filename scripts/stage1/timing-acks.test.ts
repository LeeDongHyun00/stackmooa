// "확인했어요"라고 답한 뒤 정말 조용한가(9-3). 늘 3%가 실패하는 서비스의 일주일을 무작위 요청으로 본다.

import assert from "node:assert/strict";
import { test } from "node:test";
import { design, HOUR, play, randomTraffic, worldOf } from "./lib/scenes.ts";

const WEEK = 7 * 24 * HOUR;
const RULES = design.rules.filter((rule) => rule.id.startsWith("a-10."));

for (const seed of [1, 2, 3]) {
  test(`9-3 늘 3%가 실패할 때 답하면 일주일 동안 알림이 0번이고, 답할 때의 두 배를 넘으면 다시 알린다(${seed})`, (t) => {
    const load = randomTraffic(seed, 300, -240, WEEK + 600, (minute) => (minute < WEEK ? 0.03 : 0.15));
    const world = worldOf({ from: -240, to: WEEK + 600, functions: load });
    const first = play(world, 0, 1000, { rules: RULES }).moments.find((one) => one.open.length > 0)?.minute;
    assert.ok(first !== undefined, "답할 문제가 열리지 않았다");
    const { moments } = play(world, 0, WEEK + 599, { rules: RULES, acknowledgeAt: first + 1 });
    assert.ok(moments[first + 1]!.findings.some((one) => one.acknowledgedAt !== null), "답이 적히지 않았다");
    const told = (from: number, to: number) => moments.filter((one) => one.minute >= from && one.minute < to).flatMap((one) => one.notices).length;
    t.diagnostic(`${first}분에 열림, 답한 뒤 ${told(first + 1, WEEK)}번`);
    assert.equal(told(first + 1, WEEK), 0);
    assert.ok(told(WEEK, WEEK + 600) >= 1, "나빠졌는데 알리지 않았다");
  });
}

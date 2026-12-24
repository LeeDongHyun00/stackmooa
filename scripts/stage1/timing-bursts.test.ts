// 한 사람이 이어서 실패할 때 거짓 알림이 얼마나 오는가(7-3). lib/timing.ts를 본다.
// 주마다 크게 다르므로 여섯 주의 평균을 본다. 목표(2번)는 평균이 넘지 않게 하고, 넘는 칸은 docs/gap-plan.md 3장에 적는다.

import assert from "node:assert/strict";
import { test } from "node:test";
import { burstNotices } from "./lib/timing.ts";

const WEEKS = [1, 2, 3, 4, 5, 6];
/** 시간당 요청 수와 일주일 평균의 상한 */
const LIMITS: [perHour: number, most: number][] = [[40, 2], [60, 2], [120, 3]];

for (const [perHour, most] of LIMITS) {
  test(`7-3 한 사람이 다섯 번 이어서 실패해도 거짓 알림이 일주일 평균 ${most}번 이하다(시간당 ${perHour}건)`, (t) => {
    const counts = WEEKS.map((seed) => burstNotices(seed, perHour));
    const mean = counts.reduce((sum, one) => sum + one, 0) / WEEKS.length;
    t.diagnostic(`여섯 주에 ${counts.join(", ")}번, 평균 ${mean.toFixed(1)}번`);
    assert.ok(mean <= most, `평균 ${mean.toFixed(1)}번`);
  });
}

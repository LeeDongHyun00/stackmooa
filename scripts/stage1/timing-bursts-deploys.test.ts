// 하루에 네 번 배포하는 바쁜 곳에서 한 사람이 이어서 실패할 때 거짓 알림이 얼마나 오는가(7-3). 배포 뒤 에러(pc-7)도 함께 본다. lib/timing.ts를 본다.
// 시간당 1,200건은 목표(2번)를 넘는다. 넘는 만큼을 docs/gap-plan.md 3장에 적고 여기서는 더 늘지 않는지 본다.

import assert from "node:assert/strict";
import { test } from "node:test";
import { burstNotices } from "./lib/timing.ts";

const WEEKS = [1, 2, 3, 4, 5, 6];
/** 시간당 요청 수와 일주일 평균의 상한 */
const LIMITS: [perHour: number, most: number][] = [[720, 2], [1200, 3]];

for (const [perHour, most] of LIMITS) {
  test(`7-3 하루 네 번 배포하는 곳에서 거짓 알림이 일주일 평균 ${most}번 이하다(시간당 ${perHour}건)`, (t) => {
    const counts = WEEKS.map((seed) => burstNotices(seed, perHour, true));
    const mean = counts.reduce((sum, one) => sum + one, 0) / WEEKS.length;
    t.diagnostic(`여섯 주에 ${counts.join(", ")}번, 평균 ${mean.toFixed(1)}번`);
    assert.ok(mean <= most, `평균 ${mean.toFixed(1)}번`);
  });
}

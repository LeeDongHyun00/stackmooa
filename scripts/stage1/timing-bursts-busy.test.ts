// 바쁜 곳에서 한 사람이 이어서 실패할 때 거짓 알림이 얼마나 오는가(7-3). lib/timing.ts를 본다.

import assert from "node:assert/strict";
import { test } from "node:test";
import { burstNotices } from "./lib/timing.ts";

for (const perHour of [720, 1200, 3600]) {
  test(`7-3 바쁜 곳에서 한 사람이 다섯 번 이어서 실패해도 거짓 알림이 일주일 평균 2번 이하다(시간당 ${perHour}건)`, (t) => {
    const counts = [1, 2, 3].map((seed) => burstNotices(seed, perHour));
    const mean = counts.reduce((sum, one) => sum + one, 0) / counts.length;
    t.diagnostic(`세 주에 ${counts.join(", ")}번, 평균 ${mean.toFixed(1)}번`);
    assert.ok(mean <= 2, `평균 ${mean.toFixed(1)}번`);
  });
}

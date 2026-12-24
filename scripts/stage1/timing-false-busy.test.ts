// 멀쩡한 서비스에 거짓 알림이 얼마나 오는가(7-3). lib/timing.ts를 본다.

import assert from "node:assert/strict";
import { test } from "node:test";
import { falseNotices } from "./lib/timing.ts";

for (const perHour of [120, 720, 3600]) {
  test(`7-3 평소 0.5%가 실패하는 일주일 동안 거짓 알림이 2번 이하다(시간당 ${perHour}건)`, (t) => {
    const counts = [1, 2, 3].map((seed) => falseNotices(seed, perHour));
    t.diagnostic(`세 주에 ${counts.join(", ")}번`);
    assert.ok(Math.max(...counts) <= 2, `한 주에 ${counts.join(", ")}번`);
  });
}

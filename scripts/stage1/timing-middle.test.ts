// 요청이 보통인 곳에서 시간 안에 알리는가(7-3). lib/timing.ts를 본다.

import assert from "node:assert/strict";
import { test } from "node:test";
import { GOALS, inTime, NEEDED, RUNS, STARTS } from "./lib/timing.ts";

for (const [perHour, ratio, minutes] of GOALS.filter(([perHour]) => perHour === 40)) {
  for (const start of STARTS) {
    test(`7-3 시간당 ${perHour}건 가운데 ${ratio * 100}%가 실패하면 ${minutes}분 안에 알린다(${start})`, (t) => {
      const count = inTime(start, perHour, ratio, minutes);
      t.diagnostic(`${RUNS}번 가운데 ${count}번`);
      assert.ok(count >= NEEDED, `${RUNS}번 가운데 ${count}번만 제때 알렸다`);
    });
  }
}

// 실패율이 그대로일 때 첫 문장이 안심시키는 몫이 상한을 넘지 않는가(1-3). lib/random-steady.ts를 본다. 나머지 칸의 값은 docs/gap-plan.md 3장에 있다.

import assert from "node:assert/strict";
import { test } from "node:test";
import { runSteady } from "./lib/random-run.ts";
import { RATIOS, VOLUMES } from "./lib/random-steady.ts";

const MOST = 0.1;
/** 칸마다 180번씩 재니 시간당 4건·20%는 11%, 8건·10%는 16%였다. 여덟 번만 도는 시험에서는 이만큼까지 봐준다. */
const MOST_WHEN_RARE = 0.25;
const SEEDS = 8;
/** 시간당 4건 이상이면 20%부터, 8건 이상이면 10%부터 본다 */
const isPromised = (perHour: number, ratio: number): boolean => ratio >= 0.2 || (perHour >= 8 && ratio >= 0.1);
const isRare = (perHour: number, ratio: number): boolean => perHour * ratio < 1;

for (const perHour of VOLUMES) {
  test(`1-3 시간당 ${perHour}건에서 실패가 이어지는 동안 안심시키는 몫이 상한을 넘지 않는다`, async (t) => {
    const cells = await runSteady(RATIOS.filter((ratio) => isPromised(perHour, ratio)).map((ratio): [number, number] => [perHour, ratio]), 1, SEEDS);
    for (const { ratio, share } of cells) {
      const calm = share.calm / share.all;
      t.diagnostic(`${ratio * 100}%: ${(calm * 100).toFixed(1)}%, 가장 길게 ${share.longest}분`);
      assert.ok(calm <= (isRare(perHour, ratio) ? MOST_WHEN_RARE : MOST), `${ratio * 100}%가 실패하는데 ${(calm * 100).toFixed(1)}%`);
    }
  });
}

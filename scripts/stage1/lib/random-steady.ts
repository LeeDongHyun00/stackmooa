// 실패율이 그대로일 때 첫 문장이 안심시키는 시간이 얼마나 되는가(1-3). 요청이 적으면 우연히 성공이 이어지는 때가 있어 0이 되지는 않는다.
// Data API는 늘 같은 비율로 실패하고 서버 함수(시간당 120건)는 멀쩡하다. 12시간씩 돌린다.

import { play, randomFrom, randomRows, worldOf, type Row, type Traffic } from "./scenes.ts";

const [FROM, TO] = [-240, 720];
const FAILS_FROM = -120;
const WARM_UP = 15;
export const VOLUMES = [4, 8, 15, 30, 60, 120, 720];
export const RATIOS = [0.03, 0.05, 0.1, 0.2, 0.35, 0.5, 1];

export interface Share { calm: number; all: number; /** 이어서 안심시킨 가장 긴 분 */ longest: number }

const REASSURING = ["headline.calm", "headline.site_only", "headline.deployed", "headline.as_before", "headline.over"];

/** 씨앗 하나의 12시간 */
export function calmShare(perHour: number, ratio: number, seed: number): Share {
  const random = randomFrom(perHour * 1009 + Math.round(ratio * 100) * 31 + seed * 7);
  const failing = randomRows(random, perHour, FROM, TO + 1, (minute) => (minute >= FAILS_FROM ? ratio : 0));
  const fine = randomRows(random, 120, FROM, TO + 1, () => 0);
  const at = (rows: Row[]): Traffic => (minute) => rows[minute - FROM] ?? null;
  const { moments } = play(worldOf({ from: FROM, to: TO + 1, functions: at(fine), api: at(failing) }), 0, TO);
  const flags = moments.filter((one) => one.minute >= WARM_UP).map((one) => REASSURING.includes(one.headlineKey));
  const runs = flags.reduce<number[]>((all, isCalm) => (isCalm ? [...all.slice(0, -1), (all.at(-1) ?? 0) + 1] : [...all, 0]), [0]);
  return { calm: flags.filter(Boolean).length, all: flags.length, longest: Math.max(...runs) };
}

export const sumShares = (shares: Share[]): Share =>
  shares.reduce((sum, one) => ({ calm: sum.calm + one.calm, all: sum.all + one.all, longest: Math.max(sum.longest, one.longest) }), { calm: 0, all: 0, longest: 0 });

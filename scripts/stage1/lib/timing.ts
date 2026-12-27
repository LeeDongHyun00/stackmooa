// 몇 분 안에 알리는가, 거짓 알림이 얼마나 오는가(7-3)를 재는 도구. 목표는 2026-12-22에 정했다(docs/gap-plan.md 3장).
// 요청은 들쭉날쭉하게 온다(푸아송). 씨앗을 고정해 늘 같은 결과가 나온다. 자료가 늦게 오는 만큼은 들어 있지 않다.
// 오래 걸려서 시험 파일을 timing-*.test.ts로 나눴다. node --test가 파일마다 따로, 함께 돌린다.

import type { EngineState } from "./engine.ts";
import { deploy, design, HOUR, play, randomTraffic, worldOf, type Traffic } from "./scenes.ts";

export const RUNS = 200;
/** 열 번 가운데 아홉 번 */
export const NEEDED = 180;
const USUAL_FAILURE = 0.002;
const STEP = 10;
const RULES = design.rules.filter((rule) => rule.id.startsWith("a-10."));
const WITH_DEPLOYS = design.rules.filter((rule) => rule.id.startsWith("a-10.") || rule.id === "pc-7.deploy-regression");
const DEPLOY_EVERY = 6 * HOUR;

/** 띠마다 요청이 가장 적은 값으로 잰다. 가장 늦게 알리는 곳이기 때문이다. */
export const GOALS: [perHour: number, ratio: number, minutes: number][] = [
  [120, 1, 10], [120, 0.5, 10], [120, 0.2, 40],
  [40, 1, 15], [40, 0.5, 50], [40, 0.2, 4 * HOUR],
  [10, 1, HOUR], [10, 0.5, 90],
  [4, 1, 2 * HOUR], [4, 0.5, 5 * HOUR],
];

/** cold: 켤 때 이미 실패 중, warm: 지켜보던 중 시작, again: 50분 실패하고 50분 멀쩡하다가 다시 */
export const STARTS = ["cold", "warm", "again"] as const;
type Start = (typeof STARTS)[number];

/** 실패가 시작되고 몇 분 뒤에 열렸는가. limit까지 열리지 않으면 Infinity */
function delay(seed: number, start: Start, perHour: number, ratio: number, limit: number): number {
  const from = start === "cold" ? 0 : -240;
  const isBad = (minute: number) => minute >= 0 || (start === "again" && minute >= -100 && minute < -50);
  const functions = randomTraffic(seed, perHour, from, limit + 1, (minute) => (isBad(minute) ? ratio : USUAL_FAILURE));
  const world = worldOf({ from, to: limit + 1, functions });
  let before: EngineState = {};
  for (let at = start === "cold" ? 1 : -120; at <= limit; at += STEP) {
    const { moments, state } = play(world, at, Math.min(at + STEP - 1, limit), { rules: RULES, before });
    const hit = moments.find((one) => one.minute >= 0 && one.open.length > 0);
    if (hit) return hit.minute;
    before = state;
  }
  return Infinity;
}

/** RUNS번 돌려 목표 시간 안에 알린 횟수 */
export function inTime(start: Start, perHour: number, ratio: number, minutes: number, runs = RUNS): number {
  const seeds = Array.from({ length: runs }, (_, i) => 900000 + perHour * 1000 + ratio * 100 + i);
  return seeds.filter((seed) => delay(seed, start, perHour, ratio, minutes) <= minutes).length;
}

/** 평소 0.5%가 실패하는 일주일 동안 보낸 알림 수. 정상화 알림은 세지 않는다. */
export function falseNotices(seed: number, perHour: number, days = 7): number {
  const week = days * 24 * HOUR;
  const world = worldOf({ from: -240, to: week, functions: randomTraffic(seed * 7919 + perHour, perHour, -240, week, () => 0.005) });
  return play(world, 0, week, { rules: RULES }).moments.flatMap((one) => one.notices).filter((one) => one.kind !== "recovered").length;
}

const BURST = 5;
/** 한 사람이 2~3분 안에 다섯 번 이어서 실패한다(다시 누르기). 평소 실패율은 같은 0.5%다. */
function burstTraffic(seed: number, perHour: number, from: number, to: number): Traffic {
  const people = randomTraffic(seed + 1, (perHour * 0.005) / BURST, from, to, () => 0);
  const calm = randomTraffic(seed, perHour * 0.995, from, to, () => 0);
  const triesAt = [2, 2, 1]; // 첫 분과 다음 분에 두 번씩, 그다음 분에 한 번
  return (minute) => {
    const errors = triesAt.reduce((sum, tries, i) => sum + tries * (people(minute - i)?.requests ?? 0), 0);
    return { requests: calm(minute)!.requests + errors, errors };
  };
}

/** 이어서 실패하는 사람이 있는 일주일 동안 보낸 알림 수. hasDeploys면 하루에 네 번 배포하고 배포 뒤 에러(pc-7)도 본다. */
export function burstNotices(seed: number, perHour: number, hasDeploys = false): number {
  const week = 7 * 24 * HOUR;
  const more = hasDeploys ? Array.from({ length: week / DEPLOY_EVERY }, (_, i) => deploy((i + 0.5) * DEPLOY_EVERY)) : [];
  const world = worldOf({ from: -240, to: week, functions: burstTraffic(seed * 7919 + perHour, perHour, -240, week), more });
  return play(world, 0, week, { rules: hasDeploys ? WITH_DEPLOYS : RULES }).moments.flatMap((one) => one.notices).filter((one) => one.kind !== "recovered").length;
}

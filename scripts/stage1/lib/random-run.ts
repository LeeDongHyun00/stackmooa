// 무작위 상황을 일꾼 여럿에게 나눠 돌리고 합친다. random.ts와 random-*.test.ts가 함께 쓴다.

import { availableParallelism } from "node:os";
import { Worker } from "node:worker_threads";
import type { Report, RuleName } from "./random-check.ts";
import { sumShares, type Share } from "./random-steady.ts";

export type Job = { kind: "scene"; seed: number; isLate: boolean } | { kind: "steady"; perHour: number; ratio: number; seed: number };

/** 화면과 다른 시험이 함께 돌 자리를 하나 남긴다. */
const WORKERS = Math.max(1, availableParallelism() - 1);

/** 일을 끝낸 일꾼이 다음 일을 가져간다. 결과는 받은 순서대로 놓는다. */
function runAll<T>(jobs: Job[]): Promise<T[]> {
  const results = new Map<number, T>();
  let next = 0;
  const work = () => new Promise<void>((resolve, reject) => {
    const worker = new Worker(new URL("./random-worker.ts", import.meta.url));
    let mine = -1;
    const take = () => {
      mine = next;
      next += 1;
      if (mine < jobs.length) worker.postMessage(jobs[mine]);
      else worker.terminate().then(() => resolve(), reject);
    };
    worker.on("message", (result: T) => { results.set(mine, result); take(); });
    worker.on("error", reject);
    take();
  });
  return Promise.all(Array.from({ length: Math.min(WORKERS, jobs.length) }, work)).then(() => jobs.map((_, i) => results.get(i)!));
}

export const runScenes = (first: number, count: number, isLate = false): Promise<Report[]> =>
  runAll<Report>(Array.from({ length: count }, (_, i) => ({ kind: "scene", seed: first + i, isLate })));

export interface Cell { perHour: number; ratio: number; share: Share }
/** 칸마다 12시간씩 seeds번 */
export async function runSteady(cells: [perHour: number, ratio: number][], firstSeed: number, seeds: number): Promise<Cell[]> {
  const jobs = cells.flatMap(([perHour, ratio]) => Array.from({ length: seeds }, (_, i): Job => ({ kind: "steady", perHour, ratio, seed: firstSeed + i })));
  const shares = await runAll<Share>(jobs);
  return cells.map(([perHour, ratio], i) => ({ perHour, ratio, share: sumShares(shares.slice(i * seeds, (i + 1) * seeds)) }));
}

export interface Tally { watched: number; broken: number; minutes: number; examples: string[] }
/** 약속 하나를 어긴 상황의 수. 오래 어긴 것부터 보여 준다. */
export function tally(reports: Report[], rule: RuleName): Tally {
  const broken = reports.filter((one) => one.broken[rule]).toSorted((a, b) => b.broken[rule]!.minutes - a.broken[rule]!.minutes);
  return {
    watched: reports.filter((one) => one.watched.includes(rule)).length, broken: broken.length,
    minutes: broken.reduce((sum, one) => sum + one.broken[rule]!.minutes, 0),
    examples: broken.map((one) => `씨앗 ${one.seed} (${one.broken[rule]!.minutes}분) ${one.broken[rule]!.example}`),
  };
}

/** 아무 일도 없는 상황에서 첫 문장마다의 몫 */
export function healthyShares(reports: Report[]): [key: string, share: number][] {
  const minutes = reports.flatMap((one) => Object.entries(one.healthy));
  const all = minutes.reduce((sum, [, count]) => sum + count, 0);
  const keys = [...new Set(minutes.map(([key]) => key))];
  return keys.map((key): [string, number] => [key, minutes.filter(([one]) => one === key).reduce((sum, [, count]) => sum + count, 0) / all]).toSorted((a, b) => b[1] - a[1]);
}

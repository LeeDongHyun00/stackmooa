// 새 씨앗으로 무작위 상황을 돌려 거짓 안심을 센다. 시험은 늘 같은 씨앗이라 여기서 다른 씨앗으로 본다.
//   node random.ts <첫 씨앗> <개수> [late]    상황마다 8시간. late는 Supabase 로그를 5분마다, 3분 늦게 받는다
//   node random.ts steady <첫 씨앗> <개수>    실패율이 그대로일 때 첫 문장이 안심시키는 몫. 칸마다 12시간씩

import { COUNTED_ONLY, RULES, type RuleName } from "./lib/random-check.ts";
import { healthyShares, runScenes, runSteady, tally } from "./lib/random-run.ts";
import { RATIOS, VOLUMES } from "./lib/random-steady.ts";

const EXAMPLES = 4;
const percent = (share: number): string => `${(share * 100).toFixed(1)}%`;

async function showScenes(first: number, count: number, isLate: boolean): Promise<void> {
  const reports = await runScenes(first, count, isLate);
  for (const rule of Object.keys(RULES) as RuleName[]) {
    const { watched, broken, minutes, examples } = tally(reports, rule);
    console.log(`${COUNTED_ONLY.includes(rule) ? "(세기만) " : ""}${RULES[rule]}: ${watched}개 가운데 ${broken}개, 모두 ${minutes}분`);
    for (const one of examples.slice(0, EXAMPLES)) console.log(`    ${one}`);
  }
  console.log("멀쩡한 상황의 첫 문장:", healthyShares(reports).map(([key, share]) => `${key} ${percent(share)}`).join(", "));
  const backs = reports.flatMap((one) => (one.backAfter === null ? [] : [one.backAfter])).toSorted((a, b) => a - b);
  const at = (share: number) => backs[Math.min(backs.length - 1, Math.floor(backs.length * share))];
  console.log(`실패가 끝난 뒤 안심시키는 말이 돌아오기까지: ${backs.length}번, 절반 ${at(0.5)}분, 열에 아홉 ${at(0.9)}분, 가장 늦음 ${at(1)}분(끝까지 안 돌아오면 Infinity)`);
  console.log(`알림: ${reports.reduce((sum, one) => sum + one.notices, 0)}번`);
}

async function showSteady(first: number, count: number): Promise<void> {
  const cells = await runSteady(VOLUMES.flatMap((perHour) => RATIOS.map((ratio): [number, number] => [perHour, ratio])), first, count);
  console.log(["시간당", ...RATIOS.map((ratio) => `${Math.round(ratio * 100)}%`)].join("\t"));
  for (const perHour of VOLUMES) {
    const row = cells.filter((one) => one.perHour === perHour).map(({ share }) => `${percent(share.calm / share.all)}(${share.longest}분)`);
    console.log([perHour, ...row].join("\t"));
  }
  console.log("괄호 안은 이어서 안심시킨 가장 긴 시간");
}

const [mode, ...rest] = process.argv.slice(2);
const [first, count] = (mode === "steady" ? rest : [mode, ...rest]).map(Number);
if (!Number.isInteger(first) || !Number.isInteger(count) || count! < 1) throw new Error("첫 씨앗과 개수를 적는다: node random.ts 30001 220");
await (mode === "steady" ? showSteady(first!, count!) : showScenes(first!, count!, rest.includes("late")));

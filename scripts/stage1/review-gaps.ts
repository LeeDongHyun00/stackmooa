// docs/stage1/10-backend-review.md에 [재현]이라고 적은 숫자를 다시 만든다. 장면 앞의 번호는 그 문서의 번호다.
// 기준 구현에 지어낸 요청을 넣어 볼 뿐 파일은 고치지 않는다. 시각은 "0분"에서 몇 분 뒤인지로 적는다.
// 요청은 고르게 오고 자료는 그 분이 끝나자마자 온다고 본다. 실제로는 자료가 늦게 오는 만큼 뒤로 밀린다.
//   node review-gaps.ts

import type { CoverageUpdate, IngestItem } from "../../docs/stage1/contracts/ingest.ts";
import { loadDemos } from "./lib/load.ts";
import {
  count, DATABASE, DATA_API, deploy, evenly, HOUR, play, quiet, say, stamp, traffic, worldOf, ZERO, type Moment, type Traffic, type When,
} from "./lib/scenes.ts";
import { addItems } from "./lib/world.ts";

const firstOpen = (moments: Moment[]) => moments.find((one) => one.open.length > 0);
const firstClosed = (moments: Moment[]) => moments.find((one) => one.closed.length > 0);
/** 첫 문장이 바뀐 차례. 바로 앞과 같은 문장만 뺀다. */
const headlines = (moments: Moment[]) => moments.map((one) => one.headline).filter((text, i, all) => text !== all[i - 1]).map((text) => `"${text}"`).join(" → ");
function opened(moments: Moment[]): string {
  const hit = firstOpen(moments);
  return hit ? `${hit.minute}분에 "${hit.headline}"` : `끝까지 알리지 않음(${moments.at(-1)!.minute}분)`;
}

// ── 장면 ─────────────────────────────────────────────────

type Scene = [title: string, run: () => string[]];

const alreadyBroken: Scene = ["1-1 앱을 켤 때 이미 함수 요청이 시간당 720건 모두 실패(504는 아니고 첫 화면은 열림)", () => {
  const { moments } = play(worldOf({ from: 0, to: 600, functions: traffic(720, { ratio: 1 }) }), 1, 600);
  return [opened(moments), `첫 문장: ${headlines(moments)}`, `60분의 함수 줄: "${moments[59]!.functions}"`];
}];

const surge: Scene = ["1-1 시간당 40건이던 함수에 분당 50건이 몰리고 15%가 실패(배포 없음)", () => {
  const [before, after] = [traffic(40), traffic(3000, { ratio: 0.15, from: 0 })];
  const { moments } = play(worldOf({ from: -240, to: 360, functions: (minute) => (minute < 0 ? before : after)(minute) }), 0, 360);
  return [opened(moments), `첫 문장: ${headlines(moments)}`];
}];

const deployAfterStart: Scene = ["1-2 앱을 켜고 몇 분 뒤 배포했고 그때부터 서버 함수의 23%가 실패(시간당 720건, 배포 뒤 5시간)", () =>
  [20, 30, 60].map((minute) => {
    const { moments } = play(worldOf({ from: 0, to: minute + 300, functions: traffic(720, { ratio: 0.23, from: minute }), more: [deploy(minute)] }), 1, minute + 300);
    const hit = firstOpen(moments);
    return `켠 지 ${minute}분에 배포 → ${hit ? `배포 ${hit.minute - minute}분 뒤에 알림` : "알리지 않음"}`;
  })];

const redLine: Scene = ["1-3 데모의 정답 가운데 선은 빨간데(3건 넘고 2% 이상이거나 20% 이상 실패) 글은 \"문제 없어요\"인 곳", () => {
  const places = loadDemos().flatMap((demo) => demo.steps.flatMap((step, i) => step.expected.flows.flatMap((flow) => {
    const state = step.expected.states.find((one) => one.target === flow.edge.split(">")[1]);
    const text = state ? say(state.summary) : "";
    return flow.failing && text.includes("문제 없어요") ? [`${demo.id} ${i + 1}단계: 실패 ${Math.round(flow.errorRatio! * 100)}%, "${text}"`] : [];
  })));
  return places.length > 0 ? places : ["없음"];
}];

const stalled: Scene = ["1-4 0분에 모든 수집이 멈췄는데 마지막 상태가 \"정상\"으로 남아 있음(24시간)", () => {
  const { moments } = play(worldOf({ from: -240, to: 0, functions: traffic(720), api: traffic(1080) }), 0, 24 * HOUR, { stopsAt: 0 });
  return [opened(moments), `첫 문장: ${headlines(moments)}`, `끝의 함수 줄: "${moments.at(-1)!.functions}"`];
}];

const expiredToken: Scene = ["2-1 0분에 Vercel 토큰이 만료됨. 읽지 못한 이유를 무엇으로 적느냐에 따라(24시간)", () =>
  (["missing_permission", "token_invalid"] as const).map((reason) => {
    const load = traffic(720);
    const world = worldOf({ from: -240, to: 24 * HOUR, functions: (minute) => (minute < 0 ? load(minute) : null) });
    const { state } = play(world, -30, -1);
    const blocked = world.coverage.filter((row) => ["OP-1", "AP-4"].includes(row.itemId)).map(({ since: _, ...row }): CoverageUpdate =>
      ({ ...row, reading: "unavailable", reason, lastSuccessAt: stamp(-1), lastAttemptAt: stamp(0) }));
    const { moments } = play(addItems(world, blocked), 0, 24 * HOUR, { before: state });
    return `${reason} → ${opened(moments)}, 첫 문장 ${headlines(moments)}`;
  })];

const clientErrors: Scene = ["3-1 Data API 요청 시간당 1,020건이 모두 4xx", () => {
  const requests = evenly(1020);
  const { moments } = play(worldOf({ from: -240, to: 360, api: (minute) => ({ requests: requests(minute), errors: 0, clientErrors: minute >= 0 ? requests(minute) : 0 }) }), 0, 360);
  return [opened(moments), `첫 문장: ${headlines(moments)}`, `Data API 줄: "${moments.at(-1)!.api}"`];
}];

const databaseErrors: Scene = ["3-2 DB가 권한 거부(42501)와 없는 칸(42703)을 분당 50건씩 돌려줌", () => {
  const errors = (each: number, dims?: Record<string, string>) => count("db.errors", DATABASE, -240, Array.from({ length: 600 }, (_, i) => (i >= 240 ? each : 0)), dims);
  const { moments } = play(worldOf({ from: -240, to: 360, more: [errors(100), errors(50, { sqlstate: "42501" }), errors(50, { sqlstate: "42703" })] }), 0, 360);
  return [opened(moments), `첫 문장: ${headlines(moments)}`];
}];

/** 처음 알리는 분은 실패가 오는 차례에 따라 달라진다. 8건 실패는 37~45분 가운데 하나다. */
const ownRequests: Scene = ["4-1 첫 화면을 함수가 그려서 앱의 확인 요청(분당 1건, 성공)이 섞일 때, 8시간", () =>
  ([[20, 8], [20, 20]] as const).flatMap(([real, failed]) => [0, 1].map((own) => {
    const load = traffic(real, { ratio: failed / real, from: 0 });
    const mixed: Traffic = (minute) => { const row = load(minute)!; return { ...row, requests: row.requests + own }; };
    const { moments } = play(worldOf({ from: -240, to: 480, functions: mixed }), 0, 480);
    return `시간당 ${real}건 중 ${failed}건 실패, ${own ? "섞임" : "섞이지 않음"} → ${opened(moments)}`;
  }))];

const emptyAnswer: Scene = ["5-1 함수가 계속 40% 실패하는데 60분부터 로그 조회가 \"성공, 0건\"으로 옴", () =>
  ([["0건으로 적으면(지금 설계)", { requests: 0, errors: 0 }], ["모름으로 적으면", null]] as const).map(([name, empty]) => {
    const load = traffic(720, { ratio: 0.4, from: 0 });
    const { moments } = play(worldOf({ from: -300, to: 360, functions: (minute) => (minute < 60 ? load(minute) : empty) }), 0, 360);
    const end = firstClosed(moments);
    return `${name} → ${end ? `${end.minute}분에 "${end.closed[0]}"` : "빈 답이 온 뒤 5시간 안에 닫히지 않음"}`;
  })];

const fixingDeploy: Scene = ["8-1 20분 전에 시작한 서버 함수의 에러(시간당 3,600건의 20%)를 0분의 배포가 고침", () => {
  const { moments } = play(worldOf({ from: -300, to: 60, functions: traffic(3600, { ratio: 0.2, from: -20, until: 0 }), more: [deploy(0)] }), -21, 60);
  const blamed = moments.filter((one) => one.open.includes("pc-7.deploy-regression"));
  const [first, last] = [blamed[0], blamed.at(-1)];
  return [first && last ? `${first.minute}분부터 ${last.minute}분까지 "${first.headline}"` : "배포를 원인이라고 하지 않음"];
}];

const goneQuiet: Scene = ["8-2 0분부터 절반이 실패하다가 60분에 요청이 뚝 끊김(그 뒤 0건, 성공한 요청 없음)", () =>
  [60, 720].map((perHour) => {
    const load = traffic(perHour, { ratio: 0.5, from: 0 });
    const { moments } = play(worldOf({ from: -240, to: 180, functions: (minute) => (minute < 60 ? load : quiet)(minute) }), 0, 180);
    const end = firstClosed(moments);
    return `시간당 ${perHour}건: ${opened(moments)} → ${end ? `끊긴 지 ${end.minute - 60}분 뒤 "${end.closed[0]}"` : "2시간 안에 닫히지 않음"}`;
  })];

const fixedWhileOff: Scene = ["8-3 서버 함수의 에러 카드가 열린 채 앱을 8시간 껐고 그사이 고쳐짐(실패 0건). 켠 뒤 카드가 남아 있는 시간", () => {
  const [offAt, onAt] = [60, 60 + 8 * HOUR];
  const isOn: When = (minute) => minute < offAt || minute >= onAt;
  // 함수의 지난 로그와 사이트 접속은 나중에 채워 올 수 없다.
  const seen = (load: Traffic): Traffic => (minute) => (isOn(minute) ? load(minute) : null);
  const cases: [string, Traffic, IngestItem[]][] = [
    ["배포 뒤 에러", traffic(720, { ratio: 0.4, from: 0, until: 200 }), [deploy(0)]],
    ["에러 증가", traffic(720, { ratio: 0.4, from: -5, until: 200 }), []],
    ["적은 요청", traffic(60, { ratio: 0.6, from: -40, until: 200 }), []],
  ];
  return cases.map(([name, load, more]) => {
    const world = worldOf({ from: -240, to: onAt + 180, functions: seen(load), isOn, more });
    const { moments: before, state } = play(world, -30, offAt);
    if (before.at(-1)!.open.length === 0) return `${name} → 끌 때 열린 카드가 없음`;
    const { moments } = play(world, onAt, onAt + 180, { before: state });
    const clear = moments.find((one) => one.open.length === 0);
    return `${name} → ${clear ? `${clear.minute - onAt}분` : "3시간 넘게"}`;
  });
}];

const flapping: Scene = ["9-2 사이트가 되다 안 되다 함. 6시간 동안 보내는 알림", () =>
  ([[5, 10], [3, 3]] as const).map(([down, up]) => {
    const { moments } = play(worldOf({ from: -120, to: 360, isUp: (minute) => (minute + 120) % (down + up) >= down }), 0, 360);
    return `${down}분 안 열리고 ${up}분 열림 → 알림 ${moments.flatMap((one) => one.notices).length}번`;
  })];

/** 날마다 02:00(한국 시각)부터 10분 동안 400건을 보내는 배치가 있다. 그 밖에는 분당 1건이다. 지난 9일과 오늘이 똑같다. */
const dailyBatch: Scene = ["9-9 분당 1건이던 Data API에 날마다 새벽 2시부터 10분 동안 400건이 더 옴. 지난 9일과 똑같은 날", () => {
  const [DAY, BATCH_AT] = [24 * HOUR, 2 * HOUR];
  const minuteOfDay = (minute: number) => (((ZERO / 60 + 9 * HOUR + minute) % DAY) + DAY) % DAY;
  const requestsAt = (minute: number) => (minuteOfDay(minute) >= BATCH_AT && minuteOfDay(minute) < BATCH_AT + 10 ? 41 : 1);
  const batchStart = Array.from({ length: DAY }, (_, i) => i).find((minute) => minuteOfDay(minute) === BATCH_AT)!;
  const from = batchStart - 4 * HOUR;
  const halves = Array.from({ length: 9 * 48 }, (_, i) => from - 9 * DAY + i * (HOUR / 2));
  const past: IngestItem = {
    type: "metric", metric: "http.requests", target: DATA_API, start: stamp(halves[0]!), stepSec: 1800, quality: "measured",
    values: halves.map((start) => Array.from({ length: HOUR / 2 }, (_, i) => requestsAt(start + i)).reduce((sum, one) => sum + one, 0)),
  };
  const world = worldOf({ from, to: batchStart + 2 * HOUR, api: (minute) => ({ requests: requestsAt(minute), errors: 0 }), more: [past] });
  const { moments } = play(world, batchStart - HOUR, batchStart + 2 * HOUR);
  const [shown, alerted] = [firstOpen(moments), moments.find((one) => one.severities.includes("warning"))];
  return [
    shown ? `화면: 2시 ${shown.minute - batchStart}분부터 "${shown.headline}"` : "화면에 나오지 않음",
    alerted ? `알림(주의부터): 2시 ${alerted.minute - batchStart}분에 "${alerted.headline}"` : "알리지 않음",
  ];
}];

const requestsStop: Scene = ["3-6 서버 함수 요청이 0분에 뚝 끊김(에러 없음). 6시간", () =>
  [720, 3600].map((perHour) => {
    const load = traffic(perHour);
    const { moments } = play(worldOf({ from: -240, to: 360, functions: (minute) => (minute < 0 ? load : quiet)(minute) }), 0, 360);
    return `시간당 ${perHour.toLocaleString("en-US")}건 → ${opened(moments)}, 첫 문장 ${headlines(moments)}`;
  })];

const SCENES = [
  alreadyBroken, surge, deployAfterStart, redLine, stalled, expiredToken, clientErrors, databaseErrors, requestsStop,
  ownRequests, emptyAnswer, fixingDeploy, goneQuiet, fixedWhileOff, flapping, dailyBatch,
];
for (const [title, run] of SCENES) console.log(`\n${title}\n${run().map((line) => `  ${line}`).join("\n")}`);

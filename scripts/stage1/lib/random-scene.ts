// 무작위 상황 하나(8시간)를 만든다. 손으로 고른 장면에는 떠올린 일만 들어 있다. 떠올리지 못한 거짓 안심은 여기서 나온다.
// 씨앗이 같으면 같은 상황이 나온다. 무엇을 지켜야 하는지는 random-check.ts에 있다.

import type { IngestItem } from "../../../docs/stage1/contracts/ingest.ts";
import { fact, SUPABASE } from "./demo-data.ts";
import {
  arrivals, AUTH, count, DATA_API, DATABASE, deploy, FUNCTIONS, randomFrom, SITE, stamp, timeOf, worldOf, type Row, type Traffic,
} from "./scenes.ts";
import type { CoverageState, World } from "./world.ts";

/** 앞의 4시간은 지난 기록이고, 0분부터 END분까지 본다. */
export const START = -240;
export const END = 480;
const BASE_5XX = 0.003;
const BASE_4XX = 0.01;
/** 창을 숨기면 Supabase 로그를 5분마다, 3분 늦게 받는다. */
const LATE_EVERY = 5;
const LATE_BY = 3;

type Random = () => number;
export interface Phase { at: number; ratio: number }
/** clump: 한 번에 몰려 오는 요청 수. phases: 실패율이 바뀌는 때 */
export interface Load { perHour: number; clump: number; kind: "5xx" | "4xx"; phases: Phase[] }
type SiteKind = "up" | "down" | "half" | "third";
type LostReason = "token_expired" | "provider_error" | "rate_limited";

export interface RandomScene {
  seed: number;
  /** 거짓이면 아무 일도 없는 상황이다. */
  trouble: boolean;
  loads: Record<string, Load>;
  site: { kind: SiteKind; from: number; until: number };
  dns: { value: string; at: number } | null;
  status: { value: string; at: number }[];
  deploys: number[];
  acknowledgeAt: number | null;
  rulesOff: string[];
  /** 모든 수집이 멈추는 분 */
  stopsAt: number | null;
  lost: { itemId: string; reason: LostReason; at: number } | null;
  /** 멀쩡한 DB에 25006이 한 건 남는 분. 읽기 전용 거래로 부른 함수가 저장하려 하면 생긴다. */
  rejectedAt: number | null;
  isLate: boolean;
}

export const pick = <T>(random: Random, from: readonly T[]): T => from[Math.floor(random() * from.length)]!;

function phasesOf(random: Random): Phase[] {
  const start = pick(random, [START, -30, 20, 60, 120, 200]) + Math.floor(random() * 15);
  const first = pick(random, [0.05, 0.1, 0.2, 0.35, 0.5, 0.75, 1]);
  const next = start + pick(random, [30, 60, 120, 200]);
  const second = random() < 0.35 ? [{ at: next, ratio: pick(random, [0.5, 0.75, 1]) }] : [];
  const end = random() < 0.5 ? [{ at: (second[0]?.at ?? start) + pick(random, [10, 30, 60, 180]), ratio: 0 }] : [];
  return [{ at: start, ratio: first }, ...second, ...end];
}

function loadOf(random: Random, hasTrouble: boolean): Load {
  const perHour = pick(random, [0, 2, 4, 8, 15, 30, 60, 120, 360, 720]);
  const clump = pick(random, [1, 1, 1, 3, 5, 10]);
  const kind = random() < 0.7 ? "5xx" : "4xx";
  const calm: Phase = { at: START, ratio: 0 };
  const isFine = !hasTrouble || random() < 0.4;
  return { perHour, clump, kind, phases: isFine ? [calm] : [calm, ...phasesOf(random)] };
}

function statusOf(random: Random): RandomScene["status"] {
  const first = { value: pick(random, ["ACTIVE_UNHEALTHY", "INACTIVE", "PAUSING", "RESTORING", "RESTORE_FAILED"]), at: pick(random, [-10, 60, 150]) };
  return random() < 0.6 ? [first, { value: pick(random, ["RESTORING", "RESTORE_FAILED", "ACTIVE_HEALTHY", "ACTIVE_UNHEALTHY"]), at: 220 }] : [first];
}

const RULES_TO_TURN_OFF = [["a-10.failing-now"], ["a-10.errors-up"], ["a-10.failing-now", "a-10.errors-up"], ["in-1.site-down"], ["pc-7.deploy-regression"]];
const later = (random: Random): number => 60 + Math.floor(random() * 200);

/** 돌려준 random으로 이어서 요청을 만든다. 값을 뽑는 순서를 바꾸면 같은 씨앗이 다른 상황이 된다. */
export function sceneOf(seed: number, isLate = false): { scene: RandomScene; random: Random } {
  const random = randomFrom(seed * 7919 + 17);
  const trouble = random() < 0.85;
  const isSick = (chance: number) => trouble && random() < chance;
  const siteFrom = Math.floor(random() * 300);
  const scene: RandomScene = {
    seed, trouble, isLate,
    loads: { [FUNCTIONS]: loadOf(random, trouble), [DATA_API]: loadOf(random, trouble), [AUTH]: loadOf(random, isSick(0.4)) },
    site: isSick(0.25) ? { kind: pick(random, ["down", "down", "half", "third"] as const), from: siteFrom, until: siteFrom + pick(random, [5, 30, 90, 600]) } : { kind: "up", from: 0, until: 0 },
    dns: isSick(0.12) ? { value: pick(random, ["wrong_target", "unverified", "failed"]), at: pick(random, [-60, 30, 90]) } : null,
    status: isSick(0.15) ? statusOf(random) : [],
    deploys: random() < 0.45 ? Array.from({ length: random() < 0.3 ? 2 : 1 }, () => Math.floor(random() * 320) - 10) : [],
    acknowledgeAt: random() < 0.4 ? 30 + Math.floor(random() * 300) : null,
    rulesOff: isSick(0.12) ? pick(random, RULES_TO_TURN_OFF) : [],
    stopsAt: isSick(0.08) ? later(random) : null,
    lost: isSick(0.08) ? { itemId: pick(random, ["AP-4", "SB-4", "OP-1", "SB-1", "DB-5", "IN-1"]), reason: pick(random, ["token_expired", "provider_error", "rate_limited"] as const), at: later(random) } : null,
    rejectedAt: random() < 0.06 ? later(random) : null,
  };
  return { scene, random };
}

export const phaseAt = (load: Load, minute: number): Phase => load.phases.findLast((one) => one.at <= minute) ?? load.phases[0]!;

function rowOf(load: Load, minute: number, random: Random): Row {
  const { ratio } = phaseAt(load, minute);
  const [serverShare, clientShare] = load.kind === "5xx" ? [Math.max(ratio, BASE_5XX), BASE_4XX] : [BASE_5XX, Math.max(ratio, BASE_4XX)];
  const requests = arrivals(load.perHour / 60 / load.clump, random) * load.clump;
  const dice = Array.from({ length: requests }, random);
  const errors = dice.filter((one) => one < serverShare).length;
  return { requests, errors, clientErrors: dice.filter((one) => one < serverShare + clientShare).length - errors };
}

export type Rows = Record<string, Row[]>;
export function rowsOf(scene: RandomScene, random: Random): Rows {
  const minutes = Array.from({ length: END + 1 - START }, (_, i) => START + i);
  return Object.fromEntries(Object.entries(scene.loads).map(([target, load]) => [target, minutes.map((minute) => rowOf(load, minute, random))]));
}

/** 이 분에 앱이 이 대상을 어디까지 읽었는가. 읽지 못한 실패까지 알라고 할 수는 없다. */
export const readTo = (scene: RandomScene, target: string, minute: number): number =>
  (scene.isLate && target !== FUNCTIONS ? Math.floor(minute / LATE_EVERY) * LATE_EVERY - LATE_BY : minute);

function isUp({ site }: RandomScene, minute: number): boolean {
  if (site.kind === "up" || minute < site.from || minute >= site.until) return true;
  if (site.kind === "down") return false;
  return site.kind === "half" ? minute % 2 === 0 : minute % 10 >= 3;
}

function databaseErrors({ rejectedAt }: RandomScene): IngestItem[] {
  const values = Array.from({ length: END + 1 - START }, (_, i) => (START + i === rejectedAt ? 1 : 0));
  return [count("db.errors", DATABASE, START, values), ...(rejectedAt === null ? [] : [count("db.errors", DATABASE, START, values, { sqlstate: "25006" })])];
}

function withLost(world: World, { lost }: RandomScene, minute: number): World {
  if (!lost || minute < lost.at) return world;
  const unread = (row: CoverageState): CoverageState => ({ ...row, reading: "unavailable", reason: lost.reason, since: stamp(lost.at), lastAttemptAt: stamp(lost.at) });
  return { ...world, coverage: world.coverage.map((row) => (row.itemId === lost.itemId && row.capability === "on" ? unread(row) : row)) };
}

/** 이 분에 앱이 갖고 있는 자료 */
export function worldAt(scene: RandomScene, rows: Rows, minute: number): World {
  const until = (target: string) => (scene.isLate && target !== FUNCTIONS ? readTo(scene, target, minute) : END + 1);
  const load = (target: string): Traffic => (at) => (at < until(target) ? rows[target]![at - START] ?? null : null);
  const more = [
    ...scene.deploys.map(deploy), ...(scene.dns ? [fact("dns.status", SITE, scene.dns.value, timeOf(scene.dns.at))] : []),
    ...scene.status.map((one) => fact("supabase.project_status", SUPABASE, one.value, timeOf(one.at))),
    ...databaseErrors(scene),
  ];
  const world = worldOf({ from: START, to: END + 1, functions: load(FUNCTIONS), api: load(DATA_API), auth: load(AUTH), isUp: (at) => isUp(scene, at), more });
  return withLost(world, scene, minute);
}

/** 이 분에 새 자료를 받는가 */
export const changesAt = (scene: RandomScene, minute: number): boolean => scene.lost?.at === minute || (scene.isLate && minute % LATE_EVERY === 0);

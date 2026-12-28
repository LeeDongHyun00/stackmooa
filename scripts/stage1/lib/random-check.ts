// 무작위 상황 하나를 1분마다 돌려, 앱이 한 말이 실제로 일어난 일과 어긋나지 않는지 본다.
// 실제로 일어난 일은 random-scene.ts가 정한 실패율이다. 엔진이 읽은 숫자로 채점하면 엔진과 함께 틀린다.

import type { Severity } from "../../../docs/stage1/contracts/common.ts";
import type { Finding } from "../../../docs/stage1/contracts/screen.ts";
import { SUPABASE } from "./demo-data.ts";
import { SEVERITY_RANK, type EngineState } from "./engine.ts";
import type { NoticeKind } from "./notify.ts";
import { changesAt, END, phaseAt, readTo, rowsOf, sceneOf, START, worldAt, type Load, type RandomScene, type Rows } from "./random-scene.ts";
import { AUTH, DATA_API, design, FUNCTIONS, NAMES, play, SITE, STALE_MINUTES, timeOf, type Moment } from "./scenes.ts";
import { GOALS } from "./timing.ts";

export const RULES = {
  clash: "노드 줄은 실패라는데 첫 문장이 안심시킴",
  server: "실패 중인데 안심시킴(5xx)",
  client: "실패 중인데 안심시킴(4xx)",
  site: "사이트가 안 열리는데 안심시킴",
  hidden: "더 심한 문제가 약한 문제에 가려짐",
  project: "프로젝트가 멈췄거나 복구에 실패했는데 안심시킴",
  stopped: "감시가 멈췄는데 안심시킴",
  unread: "대표 항목을 못 읽는데 안심시킴",
  line: "실패 중인 노드에 문제 없다고 적음",
  deploy: "실패가 먼저 시작했는데 배포 탓을 함",
  falseAlarm: "멀쩡한 곳의 거짓 알림",
  database: "멀쩡한 DB에 저장이 안 된다고 알림",
  late: "약속한 시간의 두 배가 지나도 알림 없음",
  spread: "답한 뒤 크게 번졌는데 알림 없음",
  deployClumped: "실패가 먼저 시작했는데 배포 탓을 함(몰려 옴)",
  lateClumped: "약속한 시간의 두 배가 지나도 알림 없음(몰려 옴)",
  falseRecovery: "실패가 그대로인데 정상화 알림",
} as const;
export type RuleName = keyof typeof RULES;
/** 아직 풀지 못해 세기만 하는 것. 몰려 오는 요청(1-1의 한계)은 4단계에, 정상화 알림(8-2)은 5단계에 켠다. */
export const COUNTED_ONLY: RuleName[] = ["lateClumped", "deployClumped", "falseRecovery"];

export interface Broken { minutes: number; example: string }
export interface Report {
  seed: number;
  /** 이 상황에서 볼 수 있었던 약속 */
  watched: RuleName[];
  broken: Partial<Record<RuleName, Broken>>;
  /** 아무 일도 없는 상황에서 첫 문장마다 나온 분 */
  healthy: Record<string, number>;
  notices: number;
  /** 하나뿐인 실패가 끝난 뒤 안심시키는 말이 돌아오기까지의 분. 잴 수 없는 상황이면 null */
  backAfter: number | null;
}

const REASSURING = new Set(["headline.calm", "headline.site_only", "headline.deployed", "headline.as_before", "headline.over"]);
const NO_NEWS = "headline.acknowledged";
const FAILING_LINES = new Set(["summary.failed", "summary.failed_part", "summary.site_failing", "summary.health_failing"]);
const BAD_STATUS = ["ACTIVE_UNHEALTHY", "INACTIVE", "RESTORE_FAILED"];
const WARM_UP = 15;

interface Sent { minute: number; kind: NoticeKind; rule: string; target: string }
/** 한 분에 앱이 한 말과 그때의 상황 */
interface Now { scene: RandomScene; rows: Rows; minute: number; moment: Moment; state: EngineState; isBlind: boolean }
/** 볼 수 있었던 약속. note가 있으면 어겼다. */
interface Seen { rule: RuleName; note: string | null }

const targetOf = (id: string): string => id.split("|")[1]!;
const ruleOf = (id: string): string => id.split("|")[0]!;
const nameOf = (target: string): string => NAMES[target] ?? target;
const percent = (ratio: number): string => `${Math.round(ratio * 100)}%`;
const loadText = (target: string, load: Load, ratio: number): string => `${nameOf(target)} ${load.perHour}건/시간(한 번에 ${load.clump}건) ${load.kind} ${percent(ratio)}`;

/** 첫 문장이 이 대상도 괜찮다고 말하는가. "새로운 문제가 없어요"는 답한 곳을 뺀 나머지에 대한 말이다. 프로젝트가 멈춘 것에 답했으면 그 안의 실패는 같은 일이고, 느린 것이나 도메인 주소 경고(주의)에 답했으면 그곳의 실패는 새 일이다. */
function reassures({ moment }: Now, target: string): boolean {
  if (moment.headlineKey !== NO_NEWS) return REASSURING.has(moment.headlineKey);
  const answered = moment.findings.filter((one) => one.status === "open" && one.acknowledgedAt !== null);
  const isStopped = answered.some((one) => one.ruleId === "sb-1.project-stopped") && (target === DATA_API || target === AUTH);
  const isAboutFailure = ({ ruleId, severity }: Finding) =>
    ruleId !== "in-1.slow" && !ruleId.startsWith("sb-4.") && (ruleId !== "in-3.dns-problem" || severity === "critical");
  return !isStopped && !answered.some((one) => targetOf(one.id) === target && isAboutFailure(one));
}
const seenAs = (rule: RuleName, isBroken: boolean, note: () => string): Seen => ({ rule, note: isBroken ? note() : null });

function failuresIn({ scene, rows }: Pick<Now, "scene" | "rows">, target: string, from: number, to: number): { requests: number; errors: number } {
  const { kind } = scene.loads[target]!;
  const inside = rows[target]!.slice(Math.max(0, from - START), Math.max(0, to - START));
  return inside.reduce((sum, row) => ({ requests: sum.requests + row.requests, errors: sum.errors + (kind === "5xx" ? row.errors : row.clientErrors ?? 0) }), { requests: 0, errors: 0 });
}

/** 실패율이 least 이상으로 이어지기 시작한 때. 실패율이 바뀌어도 처음부터 센다. */
const failingSince = (load: Load, minute: number, least: number): number =>
  load.phases.filter((one) => one.at <= minute).reduceRight(({ at, isOver }, one) => (isOver || one.ratio < least ? { at, isOver: true } : { at: one.at, isOver }), { at: minute, isOver: false }).at;

/** 누가 봐도 실패 중인가. 4xx는 절반이 넘어야 하기로 했으므로(03-rules.md 2장) 경계에 걸린 것은 세지 않는다. */
function isPlain(kind: Load["kind"], ratio: number, minutes: number, hour: { requests: number; errors: number }): boolean {
  const { least, share, after } = PLAIN[kind];
  if (ratio < share || minutes < after) return false;
  const isMany = hour.errors >= least && hour.errors / hour.requests >= share;
  return isMany || (hour.errors >= 2 && hour.errors === hour.requests);
}

const PLAIN = { "5xx": { least: 3, share: 0.2, after: 30 }, "4xx": { least: 6, share: 0.6, after: 60 } };

function watchLoads(now: Now): Seen[] {
  const { scene, minute, moment, isBlind } = now;
  if (isBlind) return [];
  return Object.entries(scene.loads).flatMap(([target, load]): Seen[] => {
    const known = readTo(scene, target, minute);
    const { ratio } = phaseAt(load, known);
    if (!ratio) return [];
    const since = known - failingSince(load, known, PLAIN[load.kind].share);
    const hour = failuresIn(now, target, known - Math.min(60, since), known);
    const note = () => `${loadText(target, load, ratio)} · 최근 ${hour.requests}건 가운데 ${hour.errors}건 실패 · "${moment.headline}"`;
    const line = moment.states.find((one) => one.target === target);
    const isFailing = isPlain(load.kind, ratio, since, hour);
    const isLineFailing = ratio >= 0.1 && line !== undefined && FAILING_LINES.has(line.summary.key);
    return [
      ...(isFailing ? [seenAs(load.kind === "5xx" ? "server" : "client", reassures(now, target), note), seenAs("line", ["summary.requests", "summary.requests_part"].includes(line?.summary.key ?? ""), note)] : []),
      ...(isLineFailing ? [seenAs("clash", reassures(now, target), note)] : []),
    ];
  });
}

function watchPlaces(now: Now): Seen[] {
  const { scene, minute, moment, isBlind } = now;
  const { site, stopsAt } = scene;
  if (isBlind) return minute - stopsAt! > STALE_MINUTES + 1 ? [seenAs("stopped", REASSURING.has(moment.headlineKey) || moment.headlineKey === NO_NEWS, () => moment.headline)] : [];
  const isDown = site.kind !== "up" && minute < site.until && minute - site.from >= (site.kind === "down" ? 3 : 20);
  const status = scene.status.findLast((one) => one.at <= minute);
  const isSick = status !== undefined && BAD_STATUS.includes(status.value) && minute - status.at >= 1;
  return [
    ...(isDown ? [seenAs("site", reassures(now, SITE), () => `${site.kind} ${site.from}분부터 · dns ${scene.dns?.value ?? "ok"} · "${moment.headline}"`)] : []),
    ...(isSick ? [seenAs("project", reassures(now, SUPABASE), () => `${status.value} ${status.at}분부터 · "${moment.headline}"`)] : []),
  ];
}

/** DB 에러 기록(DB-5)은 4단계에 대표 항목이 되면 저절로 함께 본다. */
const isMain = (itemId: string): boolean => design.registry.items.some((item) => item.id === itemId && item.mainFor.length > 0);

function watchUnread({ scene, minute, moment, isBlind }: Now): Seen[] {
  const { lost } = scene;
  if (isBlind || !lost || minute < lost.at || !isMain(lost.itemId)) return [];
  return [seenAs("unread", REASSURING.has(moment.headlineKey) || moment.headlineKey === NO_NEWS, () => `${lost.itemId} ${lost.reason} ${lost.at}분부터 · "${moment.headline}"`)];
}

function watchHidden({ scene, minute, moment, state }: Now): Seen[] {
  const shown = moment.findings.filter((one) => one.status === "open");
  const rank = (severity: Severity) => SEVERITY_RANK[severity];
  const best = Math.max(0, ...shown.map((one) => rank(one.severity)));
  return Object.values(state).flatMap(({ finding, verdict }): Seen[] => {
    if (finding?.status !== "open" || verdict !== "firing" || finding.foldedAt || finding.acknowledgedAt) return [];
    const load = scene.loads[targetOf(finding.id)];
    // 이미 끝난 실패를 길게 세고 있는 문제는 숨기는 것이 맞다.
    if (load && (load.kind === "4xx" || phaseAt(load, minute).ratio < 0.1)) return [];
    const isHidden = !shown.some((one) => one.id === finding.id) && rank(finding.severity) > best;
    return [seenAs("hidden", isHidden, () => `${finding.id} ${finding.severity} · 보이는 것 ${shown.map((one) => `${one.ruleId}:${one.severity}`).join(", ")}`)];
  });
}

const minuteOf = (time: string): number => Math.round((Date.parse(time) / 1000 - timeOf(0)) / 60);

function watchDeployBlame({ scene, moment }: Now): Seen[] {
  return moment.findings.filter((one) => one.ruleId === "pc-7.deploy-regression" && one.status === "open").flatMap((finding: Finding): Seen[] => {
    const [target, opened] = [targetOf(finding.id), minuteOf(finding.startedAt)];
    const load = scene.loads[target];
    const live = scene.deploys.filter((one) => one <= opened).toSorted((a, b) => a - b).at(-1);
    // 배포 규칙은 5xx만 본다. 4xx로 실패하던 곳에 5xx가 새로 생긴 것은 배포 탓일 수 있다.
    if (load?.kind !== "5xx" || live === undefined) return [];
    // 배포보다 5분 넘게 먼저 시작해 그대로 이어지는 실패다.
    const before = phaseAt(load, live - 5);
    return [seenAs(load.clump === 1 ? "deploy" : "deployClumped", before === phaseAt(load, opened) && before.ratio >= 0.1, () => `${loadText(target, load, before.ratio)} 배포 ${live - before.at}분 전부터`)];
  });
}

// ── 끝까지 돌린 뒤에 보는 알림의 약속 ─────────────────────────────

interface Story { scene: RandomScene; rows: Rows; sent: Sent[] }
interface Stretch { target: string; load: Load; ratio: number; before: number; beforeAt: number; start: number; until: number }

const stretchesOf = ({ loads }: RandomScene): Stretch[] => Object.entries(loads).flatMap(([target, load]) => load.phases.map((phase, i) => ({
  target, load, ratio: phase.ratio, before: load.phases[i - 1]?.ratio ?? 0, beforeAt: load.phases[i - 1]?.at ?? START,
  start: Math.max(phase.at, 0), until: Math.min(load.phases[i + 1]?.at ?? END, END),
})));

const isWatchedWell = ({ rulesOff, stopsAt, lost }: RandomScene): boolean => !rulesOff.length && stopsAt === null && !lost;
/** 이 대상의 실패를 말하는 알림인가. 토큰 만료나 정상화 알림은 실패를 알린 것이 아니다. */
const tellsFailure = (one: Sent, target: string): boolean => one.kind !== "recovered"
  && ((one.target === target && (readsRequests(one.rule) || one.rule === "ap-4.timeouts")) || (one.target === SUPABASE && target !== FUNCTIONS && one.rule.startsWith("sb-1.")));

/** 정한 시간(gap-plan.md 3장). 요청 수의 띠와 실패율로 찾는다. */
function promisedMinutes(perHour: number, ratio: number): number | null {
  const band = Math.max(0, ...GOALS.map(([one]) => one).filter((one) => perHour >= one));
  return GOALS.find(([one, least]) => one === band && ratio >= least)?.[2] ?? null;
}

function watchPromise({ scene, sent }: Story, { target, load, ratio, before, start, until }: Stretch): Seen[] {
  const promise = load.kind === "5xx" && before === 0 ? promisedMinutes(load.perHour, ratio) : null;
  // 프로젝트가 멈췄다고 이미 알렸으면 그 안의 실패를 따로 알리지 않는다.
  const isInside = scene.status.length > 0 && target !== FUNCTIONS;
  if (promise === null || isInside || !isWatchedWell(scene) || scene.acknowledgeAt !== null || until - start < 2 * promise + 10) return [];
  const isTold = sent.some((one) => tellsFailure(one, target) && one.minute >= start && one.minute <= start + 2 * promise + 5);
  return [seenAs(load.clump === 1 ? "late" : "lateClumped", !isTold, () => `${loadText(target, load, ratio)} ${start}분부터 · 약속 ${promise}분`)];
}

function watchSpread(story: Story, { target, load, ratio, before, beforeAt, start, until }: Stretch): Seen[] {
  const { scene, sent } = story;
  const at = scene.acknowledgeAt;
  if (load.kind !== "5xx" || at === null || !isWatchedWell(scene) || !before || at < beforeAt || at >= start) return [];
  if (ratio < before + 0.3 || until - start < 90 || failuresIn(story, target, start, start + 60).requests < 30) return [];
  if (!sent.some((one) => one.target === target && one.minute < at)) return [];
  // 번지기 전에 이미 다시 알렸으면 답은 풀려 있다.
  const isTold = sent.some((one) => one.target === target && one.kind !== "recovered" && one.minute > at && one.minute <= start + 90);
  return [seenAs("spread", !isTold, () => `${loadText(target, load, ratio)} · ${percent(before)}에서 번짐`)];
}

const readsRequests = (rule: string): boolean => rule.startsWith("a-10.") || rule === "pc-7.deploy-regression";

function watchRecovery({ sent }: Story, { target, load, ratio, start, until }: Stretch): Seen[] {
  if (load.kind !== "5xx" || ratio < 0.1 || until - start < 45) return [];
  const mine = sent.filter((one) => one.target === target && readsRequests(one.rule) && one.minute >= start && one.minute < until);
  const wrong = mine.find((one) => one.kind === "recovered" && one.minute - start >= 30 && until - one.minute >= 15);
  return mine.length ? [seenAs("falseRecovery", wrong !== undefined, () => `${loadText(target, load, ratio)} ${wrong!.minute}분 ${wrong!.rule}`)] : [];
}

function watchQuiet({ sent }: Story, { target, load }: Stretch): Seen[] {
  if (load.phases.length > 1 || !load.perHour) return [];
  const wrong = sent.filter((one) => one.target === target && one.kind === "opened" && readsRequests(one.rule));
  return [seenAs("falseAlarm", wrong.length > 0, () => `${loadText(target, load, 0)} ${wrong[0]!.minute}분 ${wrong[0]!.rule}`)];
}

function watchStory(story: Story): Seen[] {
  const { rejectedAt } = story.scene;
  const wasBlamed = story.sent.some((one) => one.rule === "db-6.read-only");
  return [
    ...stretchesOf(story.scene).flatMap((one) => [watchPromise, watchSpread, watchRecovery, watchQuiet].flatMap((watch) => watch(story, one))),
    ...(rejectedAt === null ? [] : [seenAs("database", wasBlamed, () => `${rejectedAt}분에 25006 한 건`)]),
  ];
}

// ── 한 상황을 끝까지 ───────────────────────────────────────────

/** 5xx 하나만 있다가 끝난 상황이면 그 끝. 돌아오는 시간은 이런 상황에서만 뜻이 있다. */
function endOfOnlyFailure(scene: RandomScene): number | null {
  const sick = Object.values(scene.loads).filter((one) => one.phases.length > 1);
  const last = sick[0]?.phases.at(-1);
  const isOnly = sick.length === 1 && scene.site.kind === "up" && !scene.dns && !scene.status.length && !scene.lost && scene.stopsAt === null;
  return isOnly && sick[0]!.kind === "5xx" && last!.ratio === 0 && last!.at > 30 && last!.at < 300 ? last!.at : null;
}

function brokenIn(seen: Seen[]): Report["broken"] {
  const rules = [...new Set(seen.filter((one) => one.note !== null).map((one) => one.rule))];
  return Object.fromEntries(rules.map((rule) => {
    const notes = seen.filter((one) => one.rule === rule && one.note !== null);
    return [rule, { minutes: notes.length, example: notes[0]!.note! }];
  }));
}

const countBy = (keys: string[]): Record<string, number> =>
  Object.fromEntries([...new Set(keys)].map((key) => [key, keys.filter((one) => one === key).length]));

export function checkScene(seed: number, isLate = false): Report {
  const { scene, random } = sceneOf(seed, isLate);
  const rows = rowsOf(scene, random);
  const seen: Seen[] = [];
  const sent: Sent[] = [];
  const headlines: { minute: number; key: string }[] = [];
  const { rulesOff, stopsAt, acknowledgeAt } = scene;
  const options = { rulesOff, stopsAt: stopsAt ?? Infinity, acknowledgeAt: acknowledgeAt ?? undefined };
  let world = worldAt(scene, rows, 0);
  let last: Pick<ReturnType<typeof play>, "state" | "acks" | "log"> = { state: {}, acks: {}, log: {} };
  for (let minute = 0; minute <= END; minute += 1) {
    if (changesAt(scene, minute)) world = worldAt(scene, rows, minute);
    const result = play(world, minute, minute, { ...options, before: last.state, acks: last.acks, log: last.log });
    last = result;
    const moment = result.moments[0]!;
    sent.push(...moment.notices.map((one) => ({ minute, kind: one.kind, rule: ruleOf(one.findingId), target: targetOf(one.findingId) })));
    if (minute < WARM_UP) continue;
    headlines.push({ minute, key: moment.headlineKey });
    const now: Now = { scene, rows, minute, moment, state: result.state, isBlind: stopsAt !== null && minute >= stopsAt };
    seen.push(...[watchLoads, watchPlaces, watchUnread, watchHidden, watchDeployBlame].flatMap((watch) =>
      watch(now).map((one) => ({ ...one, note: one.note && `${minute}분: ${one.note}` }))));
  }
  const all = [...seen, ...watchStory({ scene, rows, sent })];
  const end = endOfOnlyFailure(scene);
  const back = headlines.find((one) => end !== null && one.minute >= end && (REASSURING.has(one.key) || one.key === NO_NEWS));
  return {
    seed, watched: [...new Set(all.map((one) => one.rule))], broken: brokenIn(all),
    healthy: scene.trouble ? {} : countBy(headlines.map((one) => one.key)), notices: sent.length,
    backAfter: end === null ? null : (back?.minute ?? Infinity) - end,
  };
}

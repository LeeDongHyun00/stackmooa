// 틀린 엔진이 시험에서 떨어지는가(7-1). 임시 폴더에 복사한 뒤 한 곳씩 일부러 틀리게 고쳐 장면을 돌린다. 저장소의 파일은 고치지 않는다.
//   node mutants.ts       몇 분 걸린다. 하나라도 살아남으면 종료 코드 1로 끝난다.
//   node mutants.ts 2/3   셋으로 나눈 것 가운데 둘째만 돌린다. CI가 이렇게 나눠 돌린다.

import { spawn } from "node:child_process";
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "../..");
const AT_ONCE = 4;
const LIB = "scripts/stage1/lib/";

interface Mutant { name: string; file: string; from: string; to: string }
const MUTANTS: Mutant[] = [
  { name: "요청이 끊기면 회복이라고 한다", file: `${LIB}engine.ts`, from: "if (open && rule.recoveredBySuccess && !sawSuccess(context, clearSince))", to: "if (Boolean(0) && open)" },
  { name: "판단하지 못해도 괜찮다고 한다", file: `${LIB}verdict.ts`, from: 'return { verdict: entry.verdict, reason: entry.reason };', to: 'return { verdict: "clear", reason: null };' },
  { name: "못 읽는 동안을 조용했던 시간으로 센다", file: `${LIB}engine.ts`, from: "if (isBlind) {", to: "if (isBlind && !open) {" },
  { name: "수집이 멈춰도 마지막 상태를 믿는다", file: `${LIB}world.ts`, from: "  if (!world.coverage.some(isExpired)) return topology", to: "  if (world.coverage.length >= 0 || isExpired) return topology" },
  { name: "평소를 1시간 칸으로 쌓는다", file: `${LIB}world.ts`, from: "export const USUAL_STEP_SEC = 1800;", to: "export const USUAL_STEP_SEC = 3600;" },
  { name: "배포 앞뒤를 나누지 않는다", file: "docs/stage1/rules/checks.json", from: '"windowSec": 600, "split": {"at": "deploy", "side": "after"} },\n        "requests"', to: '"windowSec": 600 },\n        "requests"' },
  { name: "꺼지기 전의 문제를 지금 일이라고 한다", file: `${LIB}engine.ts`, from: "if (!entry || now - entry.at <= PAUSED_SEC) return entry;", to: "if (!entry || now >= entry.at) return entry;" },
  { name: "되풀이되는 문제를 열릴 때마다 알린다", file: `${LIB}engine.ts`, from: "export const REOPEN_SEC = 3600;", to: "export const REOPEN_SEC = -1;" },
  { name: "정상화를 기다리지 않고 알린다", file: `${LIB}notify.ts`, from: "const SETTLED_SEC = [0, 1800, 3 * 3600];", to: "const SETTLED_SEC = [0, 0, 0];" },
  { name: "이어받은 문제를 다시 알린다", file: `${LIB}notify.ts`, from: "    if (!from) return all;", to: "    if (from || !from) return all;" },
  { name: "스테이징의 결과를 운영으로 읽는다", file: `${LIB}world.ts`, from: "    && splits.every((name) => one.dims?.[name] === undefined));", to: "    && splits.length >= 0);" },
  { name: "확인했다는 답을 잊는다", file: `${LIB}engine.ts`, from: "  return isWorse ? null : ack.at;", to: "  return isWorse || ack ? null : ack;" },
  { name: "나빠져도 답을 지키고 조용히 있다", file: `${LIB}engine.ts`, from: "  return isWorse ? null : ack.at;", to: "  return isWorse ? ack.at : ack.at;" },
  { name: "뚝 끊긴 요청을 넘긴다", file: `${LIB}verdict.ts`, from: "if (hasStopped(input, target))", to: "if (Boolean(0) && hasStopped(input, target))" },
  { name: "규칙이 없는 실패를 넘긴다", file: `${LIB}verdict.ts`, from: "if (hasUnruledFailure(input, target, kind))", to: "if (Boolean(0) && hasUnruledFailure(input, target, kind))" },
  { name: "표본이 모자라면 이상 없음으로 본다", file: `${LIB}engine.ts`, from: 'return result(enough === false ? "insufficient" : "unavailable");', to: 'return result(enough === false ? "clear" : "unavailable");' },
  { name: "못 읽은 구간을 0으로 센다", file: `${LIB}world.ts`, from: "export const MIN_KNOWN_RATIO = 0.8;", to: "export const MIN_KNOWN_RATIO = 0;" },
  { name: "4xx를 성공으로 센다", file: `${LIB}engine.ts`, from: ' - sum("http.client_errors")', to: "" },
  { name: "덮던 문제가 닫히면 이어지는 문제도 숨긴다", file: `${LIB}engine.ts`, from: "  if (isStillHappening(input, state, finding)) return false;\n", to: "" },
  { name: "4xx가 많으면 나아졌다고 하지 않는다", file: `${LIB}engine.ts`, from: "successes >= serverErrors", to: 'successes * 2 >= sum("http.requests")' },
  { name: "끝난 에러를 다른 이름으로 새로 알린다", file: `${LIB}engine.ts`, from: "return isLeftover || ", to: "return " },
  { name: "내 인터넷이 끊긴 것을 사이트 탓으로 한다", file: `${LIB}seen.ts`, from: '"last", CONTROL_SEC) === 0', to: '"last", CONTROL_SEC) === -1' },
  { name: "연결선의 실패를 첫 문장에서 뺀다", file: `${LIB}home.ts`, from: "hasFailingCaller(input, target, FLOW_WINDOW_SEC) ? \"failed\" as const : troubleNow(input, target)", to: "troubleNow(input, target)" },
  { name: "읽지 못하게 돼도 정상화됐다고 알린다", file: `${LIB}notify.ts`, from: " || !isCalm(entry)", to: "" },
  { name: "끈 규칙이 볼 장애를 첫 문장에서 뺀다", file: `${LIB}home.ts`, from: "const troubles = others.map(", to: 'const troubles = others.filter((state) => state.verdict === "clear").map(' },
  { name: "꺼지기 전의 값으로 지난밤을 되짚는다", file: `${LIB}off-gap.ts`, from: "world: fresh, rules: onlyFacts", to: "rules: onlyFacts" },
  { name: "오래 끊긴 곳을 원래 뜸한 곳으로 본다", file: `${LIB}verdict.ts`, from: "query, last - DAY, last)", to: "query, from - DAY, from)" },
  { name: "끈 규칙을 숨긴다", file: `${LIB}verdict.ts`, from: "some((rule) => isOff(input, rule))", to: "some((rule) => isOff(input, rule) && !rule)" },
  { name: "최근 10분만 보고 실패가 끝났다고 한다", file: `${LIB}seen.ts`, from: "  const hour = seen(input, target, HOUR_SEC);\n", to: "  const hour = seen(input, target, 600);\n" },
  { name: "한 시간 안의 실패는 끝나도 이어진다고 한다", file: `${LIB}seen.ts`, from: "return expected > 0 && found <=", to: "return expected < 0 && found <=" },
  { name: "사이트가 열리는데 모른다고만 한다", file: `${LIB}home.ts`, from: "return isSiteOpen(input) ?", to: "return !input ?" },
  { name: "먼저 시작된 실패를 배포 탓으로 한다", file: "docs/stage1/rules/checks.json", from: '"justBeforeErrors": { "metric": "http.server_errors", "agg": "sum", "windowSec": 600,', to: '"justBeforeErrors": { "metric": "http.server_errors", "agg": "sum", "windowSec": 600, "dims": {"route": "/none"},' },
  { name: "앞 자료를 꺼져 있던 시간까지 세어 못 채운다", file: `${LIB}world.ts`, from: "const older = between(cellsFor(asked.whole), to - asked.withinSec, to);", to: "const older = between(cellsFor(asked.whole), to - 3600, to);" },
  { name: "다시 생긴 문제를 접은 채로 둔다", file: `${LIB}engine.ts`, from: "open ?? unfolded(again)", to: "open ?? again" },
  { name: "형제 규칙에 한 답을 모른다", file: `${LIB}engine.ts`, from: "  if (!acks || acks[id]) return acks && id;", to: "  if (acks || !acks) return acks && id;" },
  { name: "타임라인이 몇 번째 문제인지 잊는다", file: `${LIB}timeline.ts`, from: "openedAt: finding.startedAt }", to: "openedAt: null }" },
  { name: "표본 수를 모르는 것을 요청이 적다고 한다", file: `${LIB}engine.ts`, from: 'return result(enough === false ? "insufficient" : "unavailable");', to: 'return result("insufficient");' },
  { name: "평소를 배우는 중을 확인하지 못한다고 한다", file: `${LIB}engine.ts`, from: 'result(learning ? "learning" : "unavailable")', to: 'result("unavailable")' },
  { name: "못 읽는 것을 배우는 중이라고 한다", file: `${LIB}engine.ts`, from: 'result(learning ? "learning" : "unavailable")', to: 'result("learning")' },
  { name: "끈 규칙에 한 답으로 다른 규칙을 막는다", file: `${LIB}engine.ts`, from: "&& isOff(input, rule))) return undefined;", to: "&& isOff(input, rule) && !rule)) return undefined;" },
  { name: "큰 장애에 한 답을 끝없이 지킨다", file: `${LIB}engine.ts`, from: "(going.has(id) || isChronic(ack))", to: "(going.has(id) || isChronic(ack) || true)" },
  { name: "되다 안 되다 하는 사이트를 괜찮다고 한다", file: `${LIB}seen.ts`, from: "opened <= 0.7", to: "opened <= 0" },
  { name: "약한 문제가 더 심한 문제를 가린다", file: `${LIB}engine.ts`, from: "  return rank(finding) > rank(cover) || (", to: "  return rank(finding) > 99 && (" },
  { name: "다른 묶음의 규칙에도 답을 잇는다", file: `${LIB}engine.ts`, from: "const SHARES_ACK = [\"a-10.errors-up\", \"a-10.failing-now\"];", to: "const SHARES_ACK = [\"a-10.errors-up\", \"a-10.failing-now\", \"in-1.site-down\", \"in-1.health-failing\"];" },
  { name: "절반 넘게 실패하던 것이 번져도 조용히 있다", file: `${LIB}engine.ts`, from: "  return measure <= 1 && measure >", to: "  return measure < 0 && measure >" },
  { name: "답한 곳이 있으면 다른 곳의 실패를 말하지 않는다", file: `${LIB}home.ts`, from: "  const others = states.filter((state) => !answered.has(state.target));", to: "  const others = answered.size ? [] : states;" },
  { name: "답한 프로젝트 안의 실패를 새로운 문제라고 한다", file: `${LIB}home.ts`, from: "    return [self, ...", to: "    return [self].concat([]) ?? [self, ..." },
  { name: "로그인 벽이 보이는 실패를 가린다", file: `${LIB}home.ts`, from: "if (unread) return visible && isOnlyWalled(input, blind) ? visible :", to: "if (unread) return visible && !isOnlyWalled(input, blind) ? visible :" },
  { name: "몇 건뿐이면 모두 4xx여도 넘긴다", file: `${LIB}seen.ts`, from: "requests >= 2 && clientErrors === requests", to: "requests >= 20 && clientErrors === requests" },
  { name: "요청이 적은 곳의 실패를 한 시간만 본다", file: `${LIB}seen.ts`, from: "  return isPlain && ratio", to: "  return !isPlain && ratio" },
  { name: "요청이 적은 곳은 끝난 실패도 이어진다고 한다", file: `${LIB}seen.ts`, from: "const MISSED_TO_END = 4;", to: "const MISSED_TO_END = 4000;" },
  { name: "늦게 온 빈 끝부분을 0으로 센다", file: `${LIB}seen.ts`, from: "export function seen(input: SeenInput, target: string, windowSec: number): Seen {\n  const { from, end } = spanOf(input, target, windowSec);", to: "export function seen(input: SeenInput, target: string, windowSec: number): Seen {\n  const { from, end } = { from: input.now - windowSec, end: input.now };" },
  { name: "평소와 전 하루를 둘 다 넘어야 끊긴 것으로 본다", file: `${LIB}verdict.ts`, from: "? isUsedToBeBusy : usual.value >= EXPECTED_BEFORE_SILENCE;", to: "? isUsedToBeBusy : usual.value >= EXPECTED_BEFORE_SILENCE && isUsedToBeBusy && before.sum >= 24 * 40;" },
  { name: "평소나 전 하루 가운데 하나만 넘어도 끊긴 것으로 본다", file: `${LIB}verdict.ts`, from: "? isUsedToBeBusy : usual.value >= EXPECTED_BEFORE_SILENCE;", to: "? isUsedToBeBusy : usual.value >= EXPECTED_BEFORE_SILENCE || isUsedToBeBusy;" },
  { name: "덮던 문제가 닫힌 뒤 최근 10분만 본다", file: `${LIB}engine.ts`, from: 'import { isFailingNow } from "./seen.ts";', to: 'import { seen, standsOut, type SeenInput } from "./seen.ts";\nconst isFailingNow = (input: SeenInput, target: string): boolean => standsOut(seen(input, target, 600));' },
  { name: "0으로 나눈 값을 모른다고 한다", file: "scripts/stage1/lib/conditions.ts", from: "(b === 0 ? null : a / b)", to: "(b === 0 ? undefined : a / b)" },
  { name: "짧게 몰린 에러를 배포 탓으로 한다", file: "docs/stage1/rules/checks.json", from: "\"minutes\": { \"metric\": \"http.server_errors\", \"agg\": \"minutes\"", to: "\"minutes\": { \"metric\": \"http.server_errors\", \"agg\": \"sum\"" },
  { name: "배포 탓이 확실하다고 한다", file: "docs/stage1/rules/checks.json", from: "\"id\": \"pc-7.deploy-regression\",\n      \"source\": \"PC-7\",\n      \"nature\": \"incident\",\n      \"confidence\": \"suspected\"", to: "\"id\": \"pc-7.deploy-regression\",\n      \"source\": \"PC-7\",\n      \"nature\": \"incident\",\n      \"confidence\": \"confirmed\"" },
  { name: "DB 에러 한 건이면 저장이 안 된다고 한다", file: "docs/stage1/rules/database.json", from: "\"windowSec\": 600, \"dims\": {\"sqlstate\": \"53100\"} }", to: "\"windowSec\": 600 }" },
  { name: "잠든 시간도 읽지 못한 시간으로 센다", file: "scripts/stage1/lib/conditions.ts", from: "now - Math.max(seconds(item.since), runningSince)", to: "now - Math.max(seconds(item.since), runningSince * 0)" },
  { name: "꺼져 있던 동안의 토큰 만료를 되짚는다", file: "scripts/stage1/lib/off-gap.ts", from: "some((value) => \"coverage\" in value);", to: "every(() => false);" },
  { name: "깨어나면 읽지 못하는데도 문제를 닫는다", file: "docs/stage1/rules/system.json", from: "      \"holdWhen\": {\"value\": \"items\", \"gte\": 1},\n", to: "" },
  { name: "확인하지 못하는 옛 문제가 새 장애를 가린다", file: "scripts/stage1/lib/engine.ts", from: "covers(other, finding) && canHide(other, finding) && ", to: "covers(other, finding) && " },
  { name: "확인하지 못하는 옛 문제의 알림을 새 장애가 이어받는다", file: "scripts/stage1/lib/notify.ts", from: "if (other?.unconfirmedSince && ", to: "if (now < 0 && other?.unconfirmedSince && " },
  { name: "가려진 동안 한 답을 알림 기록에 적지 않는다", file: "scripts/stage1/lib/notify.ts", from: "withAnswers(inherited(rules, state, findings, log, now), state)", to: "withAnswers(inherited(rules, state, findings, log, now), Object.fromEntries(findings.map((one) => [one.id, state[one.id]!])))" },
  { name: "헬스 주소에 답하면 첫 화면의 실패도 아는 일로 친다", file: "scripts/stage1/lib/home.ts", from: "(one.trouble === \"site\" && !isSiteKnown)", to: "(one.trouble === \"site\" && !isSiteKnown && input.now < 0)" },
  { name: "느린 것에 답하면 그곳의 실패도 아는 일로 친다", file: "scripts/stage1/lib/home.ts", from: "if (!mine || !speaksOfFailure(input.rules, finding)) return [];", to: "if (!mine) return [];" },
  { name: "프로젝트 상태가 나빠진 직후에 괜찮다고 한다", file: "docs/stage1/rules/supabase.json", from: "\"PROMOTING\", \"ACTIVE_UNHEALTHY\", \"INIT_FAILED\", \"RESTORE_FAILED\", \"PAUSE_FAILED\"]", to: "\"PROMOTING\"]" },
  { name: "도메인 주소 경고에 답하면 사이트의 실패도 아는 일로 친다", file: "scripts/stage1/lib/home.ts", from: "return severity === \"critical\" && rules.some(", to: "return severity !== \"info\" && rules.some(" },
  { name: "DB 에러를 읽은 끝이 아니라 지금까지로 센다", file: "scripts/stage1/lib/verdict.ts", from: "const end = readUntil(input.world, input.vocabulary, { metric: \"db.errors\", target }, input.now);", to: "const end = Math.max(input.now, readUntil(input.world, input.vocabulary, { metric: \"db.errors\", target }, input.now));" },
  { name: "앞에 섰던 문제를 기억하지 않는다", file: "scripts/stage1/lib/engine.ts", from: "state[finding.id]?.ledOver?.includes(cover.id) === true", to: "state[finding.id]?.ledOver === null" },
  { name: "한 문제보다 앞섰으면 다른 원인보다도 앞에 선다", file: "scripts/stage1/lib/engine.ts", from: "ledOver?.includes(cover.id) === true", to: "ledOver !== undefined" },
  { name: "인터넷이 막 돌아왔는데 사이트 탓을 한다", file: "docs/stage1/rules/external.json", from: "\"min\", \"windowSec\": 120, \"on\": {\"kind\": \"client\"} },", to: "\"last\", \"windowSec\": 300, \"on\": {\"kind\": \"client\"} }," },
  { name: "되다 안 되다 하는 사이트를 정상이라고 한다", file: "scripts/stage1/lib/home.ts", from: " || probeTrouble(input, target) !== null),", to: ")," },
  { name: "항목 하나를 못 읽는 것을 첫 문장에 적지 않는다", file: "scripts/stage1/lib/home.ts", from: "const unjudged = states.filter((state) => state.verdict === \"unavailable\" &&", to: "const unjudged = states.filter((state) => state.verdict === \"unavailable\" && ![\"token_expired\", \"provider_error\", \"rate_limited\"].includes(state.reason!) &&" },
  { name: "답한 문제가 짚은 곳을 모두 아는 일로 친다", file: "scripts/stage1/lib/home.ts", from: "if (!mine || !speaksOfFailure(input.rules, finding)) return [];", to: "if (!mine || !speaksOfFailure(input.rules, finding)) return [];\n    if (finding.id) return finding.targets;" },
  { name: "두 배가 될 수 있는 실패율은 두 배만 본다", file: "scripts/stage1/lib/engine.ts", from: "return measure <= 1 && measure > before", to: "return before > 0.5 && measure <= 1 && measure > before" },
  { name: "인터넷이 끊긴 동안의 사이트를 이상 없음이라고 한다", file: `${LIB}home.ts`, from: '(judged.verdict === "clear" && saysUnread(calm) ?', to: '(judged.verdict === "clear" && !judged && saysUnread(calm) ?' },
  { name: "값을 읽지 못한 DB를 정상이라고 한다", file: `${LIB}home.ts`, from: "isUnsure(final) || saysUnread(summary)", to: "isUnsure(final)" },
  { name: "정상화를 기다리다 한 번 못 읽으면 알리지 않는다", file: "scripts/stage1/lib/notify.ts", from: "state[id]?.finding?.acknowledgedAt ? {", to: "state[id]?.finding?.acknowledgedAt || (state[id]?.finding?.status === \"resolved\" && state[id]?.verdict === \"unavailable\") ? {" },
  { name: "a stream keeps the value read before the cut", file: `${LIB}flow.ts`, from: "!place || !isReadable(input, place)", to: "!place" },
  { name: "no requests is shown as 0% failed", file: `${LIB}flow.ts`, from: "errors !== null && requests > 0;", to: "errors !== null;" },
  { name: "a partly read hour is told as the whole hour", file: `${LIB}home.ts`, from: "  return isPart ? {", to: "  return isPart && !message.key ? {" },
  { name: "the headline hides the things to take care of behind few requests", file: `${LIB}home.ts`, from: "withTodo(quietHeadline(input, states, open, later), todo.length)", to: "withTodo(quietHeadline(input, states, open, later), 0)" },
  { name: "the headline does not say that some time was not read", file: `${LIB}home.ts`, from: "gapMessage(input) ?? partlyUnread(input) ??", to: "gapMessage(input) ?? (input.now < 0 ? partlyUnread(input) : null) ??" },
  { name: "a card keeps the value read before the cut", file: `${LIB}card.ts`, from: "return !mine.length || mine.some((row) => row.capability === \"on\" && row.reading === \"ok\");", to: "return !mine.length || mine.length > 0;" },
  { name: "a lost permission does not hide the old value", file: `${LIB}card.ts`, from: "ids.includes(row.itemId) && row.capability !== \"not_applicable\")", to: "ids.includes(row.itemId) && row.capability === \"on\")" },
  { name: "a card counts a partly read hour as a whole hour", file: `${LIB}trend.ts`, from: "if (isPart && readSec > 0", to: "if (isPart && readSec < 0" },
  { name: "time the app was closed is told twice", file: `${LIB}unread.ts`, from: ".filter((one) => !isTold(one))", to: ".filter((one) => !isTold(one) || one)" },
  { name: "one missed reading is called an outage", file: `${LIB}unread.ts`, from: "export const MIN_UNREAD_SEC = 180;", to: "export const MIN_UNREAD_SEC = 60;" },
  { name: "places cut off together get a line each", file: `${LIB}unread.ts`, from: "const SAME_TIME_SEC = 120;", to: "const SAME_TIME_SEC = 0;" },
  { name: "a rise in severity gets no line of its own", file: `${LIB}steps.ts`, from: "if (isWorse) return [...steps, { at: updatedAt, severity, title, worst: told }];", to: "if (isWorse) return steps;" },
  { name: "every change of severity gets a line", file: `${LIB}steps.ts`, from: "steps.every((step) => SEVERITY_RANK[step.severity] < SEVERITY_RANK[severity])", to: "steps.at(-1)!.severity !== severity" },
  { name: "the first line of a problem carries its highest severity", file: `${LIB}timeline.ts`, from: "kind: \"finding.opened\", at, severity, message:", to: "kind: \"finding.opened\", at, severity: finding.peakSeverity, message:" },
  { name: "a list that was never read is called fine", file: `${LIB}monitor.ts`, from: "return [isRead ?", to: "return [isRead || set ?" },
  { name: "learning days follow the fastest metric", file: `${LIB}monitor.ts`, from: "Math.min(LEARNING_DAYS, ...days)", to: "Math.min(LEARNING_DAYS, Math.max(...days))" },
  { name: "needs setup and unsupported are swapped", file: `${LIB}monitor.ts`, from: "needsSetup: count((row) => row.capability === \"needs_setup\"), unsupported: count((row) => row.capability === \"unsupported\")", to: "needsSetup: count((row) => row.capability === \"unsupported\"), unsupported: count((row) => row.capability === \"needs_setup\")" },
  { name: "not applicable is counted as 0", file: `${LIB}monitor.ts`, from: "notApplicable: count((row) => row.capability === \"not_applicable\")", to: "notApplicable: count((row) => row.capability === \"not_applicable\") * 0" },
  { name: "an unread item gets a rule's answer", file: `${LIB}monitor.ts`, from: "if (row.capability !== \"on\" || row.reading !== \"ok\") return", to: "if (row.capability !== \"on\") return" },
  { name: "a card does not name the problem its stone shows", file: `${LIB}monitor.ts`, from: "return own.some((row) => row.verdict === \"firing\") ? own :", to: "return own.length ? own :" },
  { name: "a deploy's errors are told as a failed deploy", file: `${LIB}monitor.ts`, from: "return rule.requires.includes(item.id) && usesValueOf(input, rule, item.coverageOn);", to: "return rule.requires.includes(item.id);" },
  { name: "one failure paints a stream", file: `${LIB}flow.ts`, from: "(errors >= FAILURES_TO_PAINT || isFiring)", to: "(errors >= 1 || isFiring)" },
  { name: "a firing place with one failure leaves its stream unpainted", file: `${LIB}flow.ts`, from: "(errors >= FAILURES_TO_PAINT || isFiring)", to: "(errors >= FAILURES_TO_PAINT)" },
  { name: "any firing place paints every stream", file: `${LIB}flow.ts`, from: "state.target === place && state.verdict", to: "state.verdict" },
  { name: "a place with a failure is called fine", file: `${LIB}home.ts`, from: "if (failed > 0) return ofLastHour", to: "if (failed < 0) return ofLastHour" },
  { name: "what was filled in later is forgotten", file: `${LIB}unread.ts`, from: "filledWith(places).length)", to: "0)" },
  { name: "a place is called filled in before a value came", file: `${LIB}unread.ts`, from: "{ from, to }) < MIN_UNREAD_SEC;", to: "{ from, to }) < DAY;" },
  { name: "a second try counts as a second outage", file: `${LIB}unread.ts`, from: "(one.to === null || from === one.from)", to: "one.to === null" },
  { name: "the count of few failures looks at the wrong hours", file: `${LIB}home.ts`, from: "failingFew(input, failing.target, HOUR)", to: "failingFew(input, failing.target, 600)" },
  { name: "an outage that was filled in loses its line", file: `${LIB}unread.ts`, from: "}), ...alone.map(", to: "}), ...alone.slice(alone.length).map(" },
  { name: "quiet nights without a response time are never learnt", file: `${LIB}monitor.ts`, from: "base.metric === \"http.latency_ms\" ? \"http.requests\" : base.metric", to: "base.metric" },
  { name: "nine requests are enough to call a place fine", file: "docs/stage1/rules/traffic.json", from: '{"value": "requestsLong", "gte": 10},', to: '{"value": "requestsLong", "gte": 5},' },
  { name: "a failure needs ten requests to be told", file: "docs/stage1/rules/traffic.json", from: '{ "all": [{"value": "errorsTen", "gte": 1}, {"any": [{"value": "errorsTen", "gte": 3},', to: '{ "all": [{"value": "errorsTen", "gte": 100}, {"any": [{"value": "errorsTen", "gte": 3},' },
  { name: "few requests hide the things to take care of", file: `${LIB}home.ts`, from: "new Set([\"few_requests\", ", to: "new Set([" },
  { name: "a few failures hide the things to take care of", file: `${LIB}home.ts`, from: "\"failing_few_where\", \"failing_where\"", to: "\"failing_where\"" },
  { name: "a value that is not there yet counts as read", file: `${LIB}unread.ts`, from: "const end = readUpTo(input, WATCHED[kind]!, id);", to: "const end = now;" },
  { name: "a late log is called an outage", file: `${LIB}unread.ts`, from: "last.to < now && unreadable(input, id, kind)", to: "last.to < now && (unreadable(input, id, kind) || true)" },
  { name: "a place nothing was read from is called quiet", file: `${LIB}home.ts`, from: "if (readSec === 0) return UNREAD;", to: "if (readSec < 0) return UNREAD;" },
  { name: "a hole in the readings hides that the app was closed", file: `${LIB}home.ts`, from: "gapMessage(input) ?? partlyUnread(input) ??", to: "partlyUnread(input) ?? gapMessage(input) ??" },
  { name: "a check row is fine while one of its rules could not read", file: `${LIB}monitor.ts`, from: "judged.find((one) => one.verdict === \"unavailable\") ?? ", to: "" },
  { name: "a message replaces what others found", file: `${LIB}map.ts`, from: "[...byProject, ...message.places].reduce((all,", to: "[...byProject, ...message.places].reduce((all, { kind, firstSeenAt, lastSeenAt }) => ({ ...all, [kind]: widen(undefined, firstSeenAt, lastSeenAt) }), {}) ?? [].reduce((all: GroupMemory[\"places\"]," },
  { name: "the message that came last gives the name", file: `${LIB}map.ts`, from: "if (!before || isAfter(asOf, before.asOf)) return given;", to: "if (!before || asOf) return given;" },
  { name: "two names of one second depend on the order", file: `${LIB}map.ts`, from: "JSON.stringify([given.label, given.region]) > JSON.stringify([before.label, before.region])", to: "JSON.stringify(given.label) !== \"\"" },
  { name: "a late read counts as the newest", file: `${LIB}map.ts`, from: ".sort((a, b) => b - a)", to: "" },
  { name: "the same reply twice counts as two reads", file: `${LIB}map.ts`, from: "[...new Set(times.map((one) => Date.parse(one)))]", to: "times.map((one) => Date.parse(one))" },
  { name: "one complete list takes a place away", file: `${LIB}map.ts`, from: "one?.before && isAfter(one.before, seen.last)", to: "one && isAfter(one.newest, seen.last)" },
  { name: "a list read in part counts as complete", file: `${LIB}map.ts`, from: "const reads = complete ?", to: "const reads = complete || !complete ?" },
  { name: "silence takes a place away", file: `${LIB}map.ts`, from: "decidedBy === \"list\" && reads", to: "reads" },
  { name: "not found out is called not in use", file: `${LIB}map.ts`, from: "reads.every(Boolean) ? \"absent\" : \"unknown\"", to: "reads.every(Boolean) ? \"absent\" : \"absent\"" },
  { name: "one of two sources is enough to say not in use", file: `${LIB}map.ts`, from: "reads.every(Boolean) ? \"absent\"", to: "reads.some(Boolean) ? \"absent\"" },
  { name: "a place that was only called is not there", file: `${LIB}map.ts`, from: "Object.values(calls[kind] ?? {})", to: "Object.values(places[kind] ? calls[kind] ?? {} : {})" },
  { name: "a place is seen as old as its newest message", file: `${LIB}map.ts`, from: "first: earlier(before.first, first)", to: "first: later(before.first, first)" },
  { name: "a place was last seen when it was first seen", file: `${LIB}map.ts`, from: "last: later(before.last, last)", to: "last: earlier(before.last, last)" },
  { name: "two projects of one provider share roads", file: `${LIB}map.ts`, from: "from.groupId === to.groupId ||", to: "from.groupId !== null ||" },
  { name: "roads go to places that are not in use", file: `${LIB}map.ts`, from: "presence !== \"absent\"", to: "presence !== null" },
  { name: "a road to an unknown place is called seen", file: `${LIB}map.ts`, from: "isSure ? found.evidence : \"assumed\"", to: "isSure || found ? found.evidence : \"assumed\"" },
  { name: "callers without a label are called the first kind there is", file: `${LIB}map.ts`, from: "programs.length === 1 && programs[0]!.presence", to: "programs.length > 0 && programs[0]!.presence" },
  { name: "callers without a label are called the users", file: `${LIB}map.ts`, from: "(onlyProgram(nodes, to)?.id === from.id ?", to: "(onlyProgram(nodes, to)?.id === from.id || from.kind === CLIENT ?" },
  { name: "a guessed caller is called seen", file: `${LIB}map.ts`, from: "evidence: \"assumed\", firstSeenAt: calls.unknown.first", to: "evidence: \"observed\", firstSeenAt: calls.unknown.first" },
  { name: "a guessed road stays after the log answered", file: `${LIB}map.ts`, from: "&& isLogMissing ?", to: "&& (isLogMissing || read) ?" },
  { name: "a guessed road goes to a place nobody knows about", file: `${LIB}map.ts`, from: "to.presence === \"present\" && !Object", to: "!Object" },
  { name: "there is no guessed road while the log is missing", file: `${LIB}map.ts`, from: "isLogMissing ? { evidence: \"assumed\" } : null", to: "isLogMissing ? null : null" },
  { name: "everything found in the first look-back is news", file: `${LIB}place-events.ts`, from: "old === \"absent\" && node", to: "old !== \"present\" && node" },
  { name: "a place from a list says that a request came", file: `${LIB}place-events.ts`, from: "byRequest ? \"event.place.first_seen\"", to: "byRequest || node ? \"event.place.first_seen\"" },
  { name: "nobody hears that a place is gone", file: `${LIB}place-events.ts`, from: "old === \"present\" && node.presence === \"absent\"", to: "old === \"present\" && node.presence === \"unknown\"" },
  { name: "the app's own checks count as use", file: `${LIB}from-provider.ts`, from: "Array.from({ length: each }, () => check)", to: "Array.from({ length: 0 * each }, () => check)" },
  { name: "the app's own checks take away more than there was", file: `${LIB}from-provider.ts`, from: "i < counts.length && counts[i]! > own.filter((one) => one.step === i).length", to: "i < counts.length" },
  { name: "a check is taken out of every minute", file: `${LIB}from-provider.ts`, from: "(_, i) => own.filter((one) => one.step === i).length", to: "() => own.length" },
  { name: "a daily total says midnight", file: `${LIB}from-provider.ts`, from: "if (!seen || !isDaily)", to: "if (!seen || isDaily || !isDaily)" },
  { name: "the last ten minutes count as a whole look-back", file: `${LIB}from-provider.ts`, from: "complete && isDaily, places", to: "complete, places" },
  { name: "a caller nobody could tell is called zero", file: `${LIB}flow.ts`, from: "if (total === null || each.reduce((sum, one) => sum + one.value, 0) < total) return null;", to: "if (total === null) return null;" },
  { name: "two kinds of functions both say zero", file: `${LIB}flow.ts`, from: "if (!callers.includes(\"unknown\") && unlabelled > 0 && requests === 0) return null;", to: "" },
  { name: "a guessed number is called measured", file: `${LIB}flow.ts`, from: "isGuessed: unlabelled > 0", to: "isGuessed: unlabelled < 0" },
  { name: "a borrowed share is told", file: `${LIB}flow.ts`, from: "const hasShare = road.failures === \"counted\" &&", to: "const hasShare =" },
  { name: "a road without its own failures is painted", file: `${LIB}flow.ts`, from: "road.failures !== \"unknown\" && errors", to: "errors" },
  { name: "a road without its own time shows a time", file: `${LIB}flow.ts`, from: "road.hasTime && requests > 0", to: "requests > 0" },
  { name: "a time from before is shown without requests", file: `${LIB}flow.ts`, from: "road.hasTime && requests > 0", to: "road.hasTime" },
  { name: "a road says five minutes whatever it read", file: `${LIB}flow.ts`, from: "    windowSec, failing, slow: time.slow,", to: "    windowSec: FLOW_WINDOW_SEC, failing, slow: time.slow," },
  { name: "every road shows the time of all callers", file: `${LIB}flow.ts`, from: "if (!parts.length) return", to: "if (parts) return" },
  { name: "callers' times are not weighted", file: `${LIB}flow.ts`, from: "sum + one.ms * one.requests, 0) / all", to: "sum + one.ms, 0) / parts.length" },
  { name: "a timeout is called slow", file: `${LIB}flow.ts`, from: "failing, slow: time.slow,", to: "failing, slow: time.slow || Boolean(timeouts)," },
  { name: "the share of timeouts is not told", file: `${LIB}flow.ts`, from: "...(timeouts === null ? {} :", to: "...(timeouts !== null ? {} :" },
  { name: "realtime shows its openings as requests", file: `${LIB}flow.ts`, from: "  if (road.lasting) return { ...none, windowSec, failing, basis: \"measured\" };\n", to: "" },
  { name: "failures of a few callers are lost among the others", file: `${LIB}seen.ts`, from: "callerGroups(nodes, to).some(", to: "callerGroups(nodes, to).slice(9).some(" },
  { name: "refused is called failed", file: `${LIB}seen.ts`, from: "badClient(one) ? \"refused\"", to: "badClient(one) ? \"failed\"" },
  { name: "refusals are told before failures", file: `${LIB}seen.ts`, from: "found.includes(\"failed\") ? \"failed\" : found.includes(\"refused\") ? \"refused\"", to: "found.includes(\"refused\") ? \"refused\" : found.includes(\"failed\") ? \"failed\"" },
  { name: "an unknown place is fine", file: `${LIB}verdict.ts`, from: "  if (isUnknownPlace(input, target)) return", to: "  if (isUnknownPlace(input, target) && !kind) return" },
  { name: "an unknown place looks like any other", file: `${LIB}home.ts`, from: "if (node.presence === \"unknown\") return PLACE_UNKNOWN;", to: "" },
  { name: "an unknown place is counted in its project", file: `${LIB}home.ts`, from: "!isUnknownPlace(input, part.target));", to: "part.target);" },
  { name: "the headline is calm beside an unknown place", file: `${LIB}home.ts`, from: "if (unknownPlaces) return", to: "if (unknownPlaces < 0) return" },
  { name: "one failure among few requests is kept quiet", file: `${LIB}home.ts`, from: "  if (failed > 0) return", to: "  if (failed > 0 && judged.verdict === \"clear\") return" },
  { name: "what is fine is not said beside a place that was not read", file: `${LIB}home.ts`, from: "(partlyFine(input, states, open) ?? unread)", to: "unread" },
  { name: "a new place never says when its first request came", file: `${LIB}home.ts`, from: "isJudgedByRequests(input, kind) ? null : firstRequest(input, target);", to: "isJudgedByRequests(input, kind) ? null : null;" },
  { name: "a place that may not exist gets the requests without a label", file: `${LIB}map.ts`, from: "programs[0]!.presence === \"present\" ?", to: "programs[0]!.presence !== \"absent\" ?" },
  { name: "not in use is believed for ever", file: `${LIB}world.ts`, from: "isMapOld(world.memory, now, world.events) ?", to: "!world.memory ?" },
  { name: "a place from a deployment is forgotten after two days", file: `${LIB}map.ts`, from: "Math.max(read, ...readAt(absentWhile))", to: "read" },
  { name: "another project's visitors are shown at this site", file: `${LIB}flow.ts`, from: "node.kind === \"vercel.functions\" && node.groupId === endsOf(input, edge).to.groupId", to: "node.kind === \"vercel.functions\" && node.presence === \"present\"" },
  { name: "the same requests are shown on two roads", file: `${LIB}flow.ts`, from: "  if (hasTwin(nodes, from, to)) return null;\n", to: "" },
  { name: "one of two possible senders is called seen", file: `${LIB}map.ts`, from: "hasTwin(nodes, from, to) ? \"assumed\" : \"observed\"", to: "hasTwin(nodes, from, to) ? \"observed\" : \"observed\"" },
  { name: "a log a little behind is called missing", file: `${LIB}map.ts`, from: "const LOG_LATE_MS = 3600 * 1000;", to: "const LOG_LATE_MS = 0;" },
  { name: "a check just before the next minute makes login used", file: `${LIB}from-provider.ts`, from: "CLOCK_SLACKS_SEC.map(", to: "CLOCK_SLACKS_SEC.slice(0, 1).map(" },
  { name: "the card does not say that direct connections are not seen", file: `${LIB}card.ts`, from: "...(DIRECT.includes(node.kind) ? [{ key: \"note.direct_database\" }] : [])", to: "" },
  { name: "refused openings of realtime are left out", file: `${LIB}from-provider.ts`, from: "      series(\"http.client_errors\", target,", to: "      series(\"http.client_errors\", kind === \"supabase.realtime\" ? group.id : target," },
  { name: "whoever realtime turned away counts as an opening", file: `${LIB}card.ts`, from: "requests - serverErrors - clientErrors", to: "requests - serverErrors + 0 * clientErrors" },
  { name: "storage is fine while its log can't be read", file: "docs/stage1/registry/items.json", from: "\"mainFor\": [\"supabase.data_api\", \"supabase.storage\", \"supabase.realtime\"]", to: "\"mainFor\": [\"supabase.data_api\"]" },
  { name: "Flutter is nobody", file: "docs/stage1/collectors/supabase-logs.json", from: "'%supabase-flutter/%', 'phone'", to: "'%nobody/%', 'phone'" },
  { name: "requests over the limit are not counted", file: `${LIB}from-provider.ts`, from: "LIMITED_PLACES.includes(kind) ?", to: "LIMITED_PLACES.includes(kind) && !kind ?" },
  { name: "an old part that comes late is news", file: `${LIB}place-events.ts`, from: "if (isFromBefore(before.memory, node, at)) return [];", to: "" },
  { name: "a line the log wrote a little late is no news", file: `${LIB}place-events.ts`, from: "const LOG_LAG_MS = 600 * 1000;", to: "const LOG_LAG_MS = -600 * 1000;" },
  { name: "a group stays fine while something is open in it", file: `${LIB}home.ts`, from: "if (!worst) return isCalmText", to: "if (worst || !worst) return isCalmText" },
  { name: "a group says what is inside before its own", file: `${LIB}home.ts`, from: "? 2 : Number(inside.includes", to: "? 0 : Number(inside.includes" },
  { name: "a group says a problem that only touches it", file: `${LIB}home.ts`, from: "2 : Number(inside.includes(targetOf(finding)))", to: "2 : 0" },
  { name: "a group says the least serious thing", file: `${LIB}home.ts`, from: "SEVERITY_RANK[levelOf(b)] - SEVERITY_RANK[levelOf(a)] || closeness", to: "closeness" },
  { name: "a group says what the user put away", file: `${LIB}home.ts`, from: "one.status === \"open\" && one.foldedAt === null && one.targets.some((target) => target === group.id", to: "one.status === \"open\" && one.targets.some((target) => target === group.id" },
  { name: "a group hides that it cannot be read behind something to take care of", file: `${LIB}home.ts`, from: "if (health === \"info\" && !isCalmText && saysUnread(group.summary)) return group;", to: "" },
  { name: "refused requests are called no problem", file: `${LIB}home.ts`, from: "if (clientErrors > 0) return", to: "if (clientErrors < 0) return" },
  { name: "a number that is only evidence keeps a rule learning", file: `${LIB}conditions.ts`, from: "learning ||= usual === \"learning\" && judged.has(name);", to: "learning ||= usual === \"learning\";" },
  { name: "a finished problem keeps what it said last", file: `${LIB}steps.ts`, from: "finding.status === \"resolved\" && worst ?", to: "finding.status !== finding.status && worst ?" },
  { name: "an open problem shows its old peak", file: `${LIB}steps.ts`, from: "finding.status === \"resolved\" && worst ?", to: "worst ?" },
  { name: "a finished problem keeps the severity it ended with", file: `${LIB}steps.ts`, from: "severity: finding.peakSeverity, ...worst", to: "...worst" },
  { name: "the last moment counts as the worst", file: `${LIB}steps.ts`, from: "sizeOf(told) >= sizeOf(last.worst))", to: "true)" },
  { name: "less free memory counts as better", file: `${LIB}steps.ts`, from: "BETTER_WHEN_HIGH.includes(first.label.key) || ", to: "" },
  { name: "fewer requests than usual count as better", file: `${LIB}steps.ts`, from: "before !== undefined && now < before", to: "before !== undefined && now < 0" },
  { name: "a new title keeps the numbers of the old one", file: `${LIB}steps.ts`, from: "last.worst.title.key !== title.key || ", to: "" },
  { name: "the first moment is not remembered as the worst", file: `${LIB}steps.ts`, from: "title, worst: told }];\n  // Only", to: "title, worst: { title, evidence: [] } }];\n  // Only" },
  { name: "failed sign-ins are called no problem", file: `${LIB}home.ts`, from: "if (failedSignIns > 0)", to: "if (failedSignIns < 0)" },
  { name: "a group is fine while a place in it has too few requests", file: `${LIB}home.ts`, from: "    ?? parts.find((part) => part.verdict === \"insufficient\") ?? parts", to: "    ?? parts" },
  { name: "a card times answers that never were", file: `${LIB}trend.ts`, from: "requests === 0 ? null : read(\"avg\"", to: "requests === -1 ? null : read(\"avg\"" },
  { name: "three failures in three hours are too few to judge", file: "docs/stage1/rules/traffic.json", from: ", {\"value\": \"errorsLong\", \"gte\": 3}]}] }", to: "]}] }" },
  { name: "a road is slow because of another caller", file: `${LIB}flow.ts`, from: "isStillSlow(ms, { caller })", to: "isStillSlow(whole)" },
  { name: "a road is slow without a problem that says so", file: `${LIB}flow.ts`, from: "if (!rule || !kind || !isTold) return false;", to: "if (!rule || !kind) return false;" },
  { name: "a road stays slow after its answers are fast again", file: `${LIB}flow.ts`, from: "{ ...def, windowSec, dims:", to: "{ ...def, dims:" },
  { name: "a road is slow only by the limits that open the problem", file: `${LIB}flow.ts`, from: "rule.holdWhen ? [rule.holdWhen] : []", to: "rule.levels.map((level) => level.when)" },
  { name: "a slow problem on another place makes a road slow", file: `${LIB}flow.ts`, from: "states.some((state) => state.target === target && state.findingIds", to: "states.some((state) => state.findingIds" },
  { name: "a slow problem about another place makes a road slow", file: `${LIB}flow.ts`, from: "state.findingIds.includes(`${SLOW_RULE}|${target}`)", to: "state.findingIds.some((id) => id.startsWith(`${SLOW_RULE}|`))" },
  { name: "a road is slow by the usual limits while the usual is learned", file: `${LIB}flow.ts`, from: "const limits = learning ? (rule.learningLevels ?? []).map((level) => level.when) : rule", to: "const limits = rule" },
  { name: "a road without requests is painted for an incident", file: `${LIB}flow.ts`, from: "looksBad(requests, errors) && (errors >= FAILURES_TO_PAINT || isFiring)", to: "(isFiring || (looksBad(requests, errors) && errors >= FAILURES_TO_PAINT))" },
  { name: "a place with too few requests is called fine", file: `${LIB}engine.ts`, from: "if (open && rule.holdWhen && rule.recoveredBySuccess) return result", to: "if (rule.holdWhen && rule.recoveredBySuccess) return result" },
  { name: "older failures of a quiet place are not counted", file: `${LIB}home.ts`, from: "failingFew(input, unsure.target, LONG_SEC)", to: "failingFew(input, unsure.target, HOUR)" },
  { name: "refused requests of a quiet place are not counted", file: `${LIB}home.ts`, from: "if (failed === 0 && refused === 0) return", to: "if (failed === 0) return" },
  { name: "a group that cannot be judged looks fine beside something to take care of", file: `${LIB}home.ts`, from: "health === \"info\" && group.verdict === \"unavailable\" ? \"unknown\" : health", to: "health" },
  { name: "refused requests of a partly read hour are told as the whole hour", file: `${LIB}home.ts`, from: "if (clientErrors > 0) return ofLastHour(input, target, {", to: "if (clientErrors > 0) return ((_: HomeInput, __: string, one: Message) => one)(input, target, {" },
  { name: "failed sign-ins of a partly read hour are told as the whole hour", file: `${LIB}home.ts`, from: "if (failedSignIns > 0) return ofLastHour(input, target, {", to: "if (failedSignIns > 0) return ((_: HomeInput, __: string, one: Message) => one)(input, target, {" },
  { name: "outages are remembered for ever", file: `${LIB}unread.ts`, from: "(one.to ?? input.now) > input.now - DAY && !open", to: "!open" },
  { name: "time the app was closed is told as filled in", file: `${LIB}unread.ts`, from: "onMap.has(one.target) && !isTold(one) && !found", to: "onMap.has(one.target) && !found" },
  { name: "a share in the title does not say how bad it was", file: `${LIB}steps.ts`, from: "one.type === \"times\" || one.type === \"percent\"", to: "one.type === \"times\"" },
  { name: "a check row says the surest answer", file: `${LIB}monitor.ts`, from: "[\"unavailable\", \"learning\", \"insufficient\", \"clear\", \"not_applicable\"]", to: "[\"unavailable\", \"not_applicable\", \"clear\", \"insufficient\", \"learning\"]" },
  { name: "a number that is only evidence says why a rule does not know", file: `${LIB}conditions.ts`, from: "\"metric\" in def && judged.has(name) ? [def]", to: "\"metric\" in def ? [def]" },
  { name: "the road says a number of its own for a problem", file: `${LIB}flow.ts`, from: "    ...(problem ? { problem } : {}),", to: "" },
  { name: "the opened place says a number of its own for a problem", file: `${LIB}trend.ts`, from: "current: isRead && told ? told.value : show(value)", to: "current: show(value)" },
  { name: "the site is fine while everything behind it fails", file: `${LIB}glance.ts`, from: "fine: fine.filter((target) => !onlyOpens(target))", to: "fine" },
  { name: "a place that could not be read is fine", file: `${LIB}glance.ts`, from: "health === \"ok\" && verdict === \"clear\"", to: "health !== \"critical\" && verdict !== \"firing\"" },
  { name: "a minute nobody read is a quiet minute", file: `${LIB}glance.ts`, from: "return knownSec >= stepSec ? Math.round(sum) : null;", to: "return Math.round(sum);" },
  { name: "an hour with a hole is as usual", file: `${LIB}glance.ts`, from: "!isTold && !requests.includes(null) && ", to: "!isTold && " },
  { name: "any hour is as usual", file: `${LIB}glance.ts`, from: "evaluate(level.when, values) === false)", to: "evaluate(level.when, values) !== null)" },
  { name: "places of one project are counted without its name", file: `${LIB}unread.ts`, from: "return group && !others.length", to: "return group && others.length" },
  { name: "a time that was not read is zero", file: `${LIB}world.ts`, from: "  if (to - from < newest.step) return undefined;", to: "  if (to - from < newest.step) return 0;" },
  { name: "a refusal on the way is no lost read", file: "docs/stage1/rules/system.json", from: `"since": { "coverage": ["provider_error", "timeout", "rate_limited", "quota_exceeded", "format_changed", "blocked_on_the_way",`, to: `"since": { "coverage": ["provider_error", "timeout", "rate_limited", "quota_exceeded", "format_changed",` },
  { name: "the end of a problem that a new deploy repaired is kept quiet", file: `${LIB}engine.ts`, from: "isJustSplit(context, values) ? \"insufficient\" : known", to: "isJustSplit(context, values) ? known : known" },
  { name: "an unread place hides an open problem", file: `${LIB}home.ts`, from: "  if (others.some(isAlarm) || visibleHeadline(input, states, others, null)) return null;\n", to: "" },
  { name: "a problem that comes back names the old deploy", file: `${LIB}engine.ts`, from: "!previous || previous.status !== \"open\" ||", to: "!previous ||" },
  { name: "failures nobody read are none", file: `${LIB}glance.ts`, from: "failures: failed.includes(null) ? null :", to: "failures:" },
  { name: "longer cells beside minutes are lost", file: `${LIB}glance.ts`, from: "Math.min(HOUR, Math.max(MINUTE, longestStep(input.world, input.vocabulary, asked, newest - HOUR, newest) ?? MINUTE))", to: "MINUTE" },
  { name: "many requests are as usual where usually nobody comes", file: `${LIB}glance.ts`, from: "values[\"usualRequests\"]].every(", to: "values[\"usualRequests\"]].some(" },
  { name: "a few minutes hide the hour they are part of", file: `${LIB}world.ts`, from: "return known < step * MIN_KNOWN_RATIO ||", to: "return known === 0 ||" },
  { name: "failures only the hour knows of are left out", file: `${LIB}world.ts`, from: " || (isCount && known < step && cell.value! > sum);", to: ";" },
  { name: "the hour wins over all of its minutes", file: `${LIB}world.ts`, from: "isCount && known < step && cell.value!", to: "isCount && cell.value!" },
  { name: "an hour that was not counted is called read", file: `${LIB}unread.ts`, from: "const CUT_SEC = 300;", to: "const CUT_SEC = 3600;" },
  { name: "requests without their failures are called fine", file: `${LIB}home.ts`, from: "  if (missesFailures(input, target)) return UNREAD;", to: "  if (missesFailures(input, target) && input.now < 0) return UNREAD;" },
  { name: "an hour that sticks out hides the minutes inside", file: `${LIB}world.ts`, from: "return isMixed ? withoutOverlap(inside, isCount) : inside;", to: "return isMixed ? withoutOverlap(all, isCount).filter((cell) => cell.from >= from && cell.to <= to) : inside;" },
  { name: "minutes and the hour over them are counted together", file: `${LIB}world.ts`, from: "return isMixed ? withoutOverlap(inside, isCount) : inside;", to: "return isMixed ? inside : inside;" },
  { name: "half hours count beside their hour", file: `${LIB}world.ts`, from: ".filter((cell) => !hours.has(slotOf(cell, HOUR)));", to: ".filter((cell) => !hours.has(\"\"));" },
  { name: "a minute weighs as much as an hour", file: `${LIB}world.ts`, from: "cell.value! * (cell.step / shortest), 0) / (lengthOf(all) / shortest);", to: "cell.value!, 0) / all.length;" },
  { name: "failures nobody has read before count as none", file: `${LIB}world.ts`, from: "  if (read === 0 || read < needed * MIN_KNOWN_RATIO) return undefined;\n", to: "" },
  { name: "a list read to its end long ago still counts as whole", file: `${LIB}world.ts`, from: "complete: base >= 0 && now - seconds(sets[base]!.asOf) <= OBJECTS_STALE_SEC,", to: "complete: base >= 0," },
  { name: "between two hourly values nothing came", file: `${LIB}world.ts`, from: "return newest && !isStale(newest, now) ? newest.to : now;", to: "return newest && now - newest.to <= STALE_FLOOR_SEC ? newest.to : now;" },
  { name: "five minutes of an hourly value are empty", file: `${LIB}seen.ts`, from: "Math.max(windowSec, stepOf(world, vocabulary, requestsOf(target), now) ?? 0)", to: "windowSec" },
  { name: "failures wait until everything is collected", file: `${LIB}home.ts`, from: "  const trouble = troubleOf(input, target);\n  if (trouble) return ofLastHour(", to: "  if (judged.reason === \"warming_up\") return { key: \"summary.warming_up\" };\n  const trouble = troubleOf(input, target);\n  if (trouble) return ofLastHour(" },
  { name: "a service nobody read yet is fine", file: `${LIB}home.ts`, from: "if (!input.world.topology.groups.length) return", to: "if (input.world.topology.groups.length < 0) return" },
  { name: "a look from the future is believed", file: `${LIB}map.ts`, from: "isForgotten(read) || isAhead(read) ||", to: "isForgotten(read) ||" },
  { name: "no functions is believed although nobody can read the project", file: `${LIB}map.ts`, from: "isForgotten(read) || isAhead(read) ||", to: "(!absentWhile && isForgotten(read)) || isAhead(read) ||" },
  { name: "no functions is believed after the next deployment", file: `${LIB}map.ts`, from: "at > read && now - at > LOOK_SEC", to: "at - read > now" },
  { name: "no functions is doubted as soon as a deployment goes live", file: `${LIB}map.ts`, from: " && now - at > LOOK_SEC", to: "" },
  { name: "a deployment of another project makes no functions doubtful", file: `${LIB}map.ts`, from: " && aliasOf(one.target) === aliasOf(id)", to: "" },
  { name: "how often functions are called is not read", file: `${LIB}from-provider.ts`, from: ".map((one) => one.kind), FUNCTIONS];", to: ".map((one) => one.kind)];" },
  { name: "an hour that is not over is sent", file: `${LIB}from-provider.ts`, from: "> asOf ? null : value", to: "> asOf + stepSec ? null : value" },
  { name: "one collector that was read is enough", file: `${LIB}reading.ts`, from: "unread[0] ?? asked[0]!", to: "asked.find(isRead) ?? asked[0]!" },
  { name: "a missing permission hides behind another reason", file: `${LIB}reading.ts`, from: 'unread.find((one) => one.reason === "missing_permission") ?? ', to: "" },
  { name: "an old success proves that it is read again", file: `${LIB}conditions.ts`, from: 'seconds(row.lastAttemptAt) > seconds(failedAt) ? "read" : "unread"', to: 'seconds(row.lastAttemptAt) >= seconds(failedAt) ? "read" : "unread"' },
  { name: "whatever else an item says counts as read again", file: `${LIB}conditions.ts`, from: 'row.reading !== "ok" || row.lastAttemptAt === null) return "unread";', to: 'row.reading !== "ok" || row.lastAttemptAt === null) return "read";' },
  { name: "a connection that was taken away is read again", file: `${LIB}conditions.ts`, from: 'all.some((one) => one.fate === "left") ? 0 : ', to: "" },
  { name: "an open problem forgets what it was about", file: `${LIB}engine.ts`, from: "(last.about ?? {}) : {}", to: "{} : {}" },
  { name: "a problem that comes back wipes out its earlier time", file: `${LIB}past.ts`, from: "if (!gone.length) return", to: "if (gone.length >= 0) return" },
  { name: "what stood behind another problem is told once it is past", file: `${LIB}replay.ts`, from: "rememberPast(past, steps, state, visibleFindings({ ...engine, world: expireCoverage(engine.world, time) }, state))", to: "rememberPast(past, steps, state, Object.values(state).flatMap((one) => (one.finding ? [one.finding] : [])))" },
  { name: "what is not built yet is told as a failed reading", file: `${LIB}home.ts`, from: 'blind.reason === "not_built" || ', to: "" },
  { name: "the project is blamed for a place in it", file: `${LIB}home.ts`, from: "!isOnlyInside(input, state, unjudged)", to: "(!isOnlyInside(input, state, unjudged) || true)" },
  { name: "a collector nobody asked yet is left out", file: `${LIB}reading.ts`, from: "answers[collector] ?? NEVER_ASKED", to: "answers[collector] ?? { ...NEVER_ASKED, reading: \"ok\" as const, reason: null }" },
  { name: "an item is as new as its newest part", file: `${LIB}reading.ts`, from: "successes[0]! : null", to: "successes.at(-1)! : null" },
  { name: "a fact stays after its collector failed and nobody notices", file: `${LIB}cross.ts`, from: ".filter((name) => !sends(name)).map(", to: ".filter((name) => !sends(name) && !name).map(" },
];

/** 0 when every scene passes. The first scene that fails is enough, so the rest is not run. One process, so that stopping it stops everything. */
function run(folder: string): Promise<number> {
  return new Promise((resolve, reject) => {
    const child = spawn(process.execPath, ["--test", "--test-isolation=none", "--test-reporter=tap", "scenes.test.ts", "scenes-review.test.ts", "map.test.ts", "home-data.test.ts", "read-again.test.ts", "limits.test.ts"],
      { cwd: join(folder, "scripts/stage1"), stdio: ["ignore", "pipe", "ignore"] });
    let line = "";
    child.stdout.setEncoding("utf8").on("data", (text: string) => {
      const lines = (line + text).split("\n");
      line = lines.pop()!;
      if (lines.some((one) => /^\s*not ok /.test(one))) child.kill();
    });
    child.on("error", reject);
    child.on("close", (code) => resolve(code ?? 1));
  });
}

async function isCaught(mutant: Mutant | null): Promise<boolean> {
  const folder = mkdtempSync(join(tmpdir(), "stackmooa-mutant-"));
  try {
    for (const part of ["scripts/stage1", "docs/stage1"]) cpSync(join(ROOT, part), join(folder, part), { recursive: true });
    if (mutant) {
      const path = join(folder, mutant.file);
      const source = readFileSync(path, "utf8").replaceAll("\r\n", "\n");
      if (source.split(mutant.from).length !== 2) throw new Error(`${mutant.name}: 고칠 곳을 찾지 못했다`);
      writeFileSync(path, source.replace(mutant.from, () => mutant.to));
    }
    return (await run(folder)) !== 0;
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

/** "2/3": every third one, from the second on. All parts together are all of them. */
function partOf(all: Mutant[], given = "1/1"): Mutant[] {
  const [part = 0, parts = 0] = (/^(\d+)\/(\d+)$/.exec(given)?.slice(1) ?? []).map(Number);
  if (part < 1 || part > parts) throw new Error(`몇 번째인지 1/3처럼 적는다: ${given}`);
  return all.filter((_, i) => i % parts === part - 1);
}

const mutants = partOf(MUTANTS, process.argv[2]);
const jobs: (Mutant | null)[] = [null, ...mutants];
const results = new Map<Mutant | null, boolean>();
async function worker(): Promise<void> {
  for (let job = jobs.shift(); job !== undefined; job = jobs.shift()) results.set(job, await isCaught(job));
}
await Promise.all(Array.from({ length: AT_ONCE }, worker));

// 고치지 않은 복사본이 떨어지면 복사가 잘못된 것이라 나머지 결과를 믿을 수 없다.
if (results.get(null)) throw new Error("고치지 않은 엔진이 장면에서 떨어졌다");
const survivors = mutants.filter((mutant) => !results.get(mutant));
for (const mutant of mutants) console.log(`${results.get(mutant) ? "✓ 떨어짐" : "✗ 살아남음"}  ${mutant.name}`);
console.log(`\n${mutants.length}개 가운데 ${mutants.length - survivors.length}개가 떨어졌다`);
process.exitCode = survivors.length ? 1 : 0;

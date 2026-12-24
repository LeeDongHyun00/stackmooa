// 무엇을 언제 알릴지 정한다. 보내기는 하지 않는다. 뜻은 docs/stage1/01-architecture.md 12장에 있다.
// 한 번 부를 때마다 보낼 알림과 새 기록을 돌려준다. 기록(Log)은 schema.sql의 notice_state 테이블이고, 보낼 알림은 notification 테이블이다.

import type { Severity } from "../../../docs/stage1/contracts/common.ts";
import type { Rule } from "../../../docs/stage1/contracts/rules.ts";
import type { Finding } from "../../../docs/stage1/contracts/screen.ts";
import { SEVERITY_RANK, type EngineState, type Entry } from "./engine.ts";
import { seconds } from "./world.ts";

/** 다시 열린 횟수마다, 이만큼 조용해야 "정상화됐어요"라고 한다(9-2). 되풀이될수록 오래 본다. 가정 */
const SETTLED_SEC = [0, 1800, 3 * 3600];
/** 되풀이되는 문제의 재알림은 아무리 잦아도 이 간격이다. 가정 */
const FLAPPING_REPEAT_SEC = 3 * 3600;

/** 덮던 문제가 닫힌 뒤에도 이만큼은 같은 일로 본다. engine.ts의 COVER_AFTER_SEC와 같다. */
const HANDOVER_SEC = 1800;

export type NoticeKind = "opened" | "worse" | "new_subjects" | "reminder" | "recovered";
export interface Notice {
  kind: NoticeKind;
  findingId: string;
  /** 같은 이름의 문제 가운데 몇 번째 것인지 가른다(9-5). */
  openedAt: string;
  severity: Severity;
  /** 같은 알림이 두 번 줄 서지 않게 막는 키(9-1). 채널마다 하나씩 쓴다. */
  dedupeKey: string;
}

interface Told { openedAt: string; at: number; kind: NoticeKind; severity: Severity; subjects: string[]; /** 답(확인했어요)을 들은 뒤인가 */ isAcknowledged: boolean }
export type Log = Record<string, Told>;

const subjectsOf = (finding: Finding): string[] => (finding.question?.subjects ?? []).filter((one) => one.answer !== "intended").map((one) => one.key);

function openKind(finding: Finding, rule: Rule, told: Told | undefined, now: number): NoticeKind | null {
  if (SEVERITY_RANK[finding.severity] < SEVERITY_RANK[rule.notify.from!]) return null;
  if (!told || told.openedAt !== finding.startedAt || told.kind === "recovered") return "opened";
  if (told.isAcknowledged || SEVERITY_RANK[finding.severity] > SEVERITY_RANK[told.severity]) return "worse";
  if (subjectsOf(finding).some((key) => !told.subjects.includes(key))) return "new_subjects";
  const { repeatSec } = rule.notify;
  if (repeatSec === null) return null;
  const every = finding.reopened > 0 ? Math.max(repeatSec, FLAPPING_REPEAT_SEC) : repeatSec;
  return now - told.at >= every ? "reminder" : null;
}

/** 닫힌 뒤 기다리는 동안 다시 참이 되었거나 읽지 못하게 됐으면 정상화됐다고 말할 수 없다. */
const isCalm = (entry: Entry | undefined): boolean => !!entry && ["clear", "insufficient", "not_applicable"].includes(entry.verdict);

function kindOf(finding: Finding, rule: Rule, told: Told | undefined, entry: Entry | undefined, now: number): NoticeKind | null {
  if (!rule.notify.from || finding.foldedAt) return null;
  if (finding.status === "open") {
    // 확인하지 못하는 동안에는 "아직도 그래요"라고 말할 근거가 없다(8-3).
    return finding.acknowledgedAt || finding.unconfirmedSince ? null : openKind(finding, rule, told, now);
  }
  const isUntold = !told || told.openedAt !== finding.startedAt || told.kind === "recovered" || told.isAcknowledged;
  if (isUntold || !finding.recovery || !rule.notify.recovered || !isCalm(entry)) return null;
  const wait = SETTLED_SEC[Math.min(finding.reopened, SETTLED_SEC.length - 1)]!;
  return now - seconds(finding.resolvedAt!) >= wait ? "recovered" : null;
}

/**
 * 같은 일을 다른 규칙이 이어받았는가. 예: "요청이 실패하고 있어요"라고 알린 뒤 "배포 뒤 에러가 늘었어요"가 그것을 덮는다.
 * 앞의 알림을 이어받아 두 번 알리지 않는다. 등급이 더 높으면 worse로 알린다. 끝난 지 오래된 알림은 이어받지 않는다.
 * 앞의 문제를 확인하지 못하게 되고 30분이 지나 시작한 것도 이어받지 않는다. 같은 일인지 알 수 없으므로 새로 알린다.
 */
function takenOver(rules: Rule[], state: EngineState, finding: Finding, log: Log, now: number): string | undefined {
  const [ruleId, target] = finding.id.split("|");
  const covers = (from: string, to: string) => rules.find((one) => one.id === from)?.covers?.includes(to) ?? false;
  return Object.keys(log).find((id) => {
    const [otherRule, otherTarget] = id.split("|");
    if (id === finding.id || otherTarget !== target || log[id]!.kind === "recovered") return false;
    if (!covers(ruleId!, otherRule!) && !covers(otherRule!, ruleId!)) return false;
    const other = state[id]?.finding;
    if (other?.unconfirmedSince && seconds(finding.startedAt) - seconds(other.unconfirmedSince) > HANDOVER_SEC) return false;
    return other?.startedAt === log[id]!.openedAt && (other.resolvedAt === null || now - seconds(other.resolvedAt) <= HANDOVER_SEC);
  });
}

function inherited(rules: Rule[], state: EngineState, findings: Finding[], log: Log, now: number): Log {
  // 확인하지 못하는 문제는 알리지 않으므로 기록을 가져가지 않는다. 가져가면 나란히 보이는 두 문제가 기록을 주고받아 다시 알린다.
  return findings.filter((one) => one.status === "open" && !one.unconfirmedSince && log[one.id]?.openedAt !== one.startedAt).reduce((all, finding) => {
    const from = takenOver(rules, state, finding, all, now);
    if (!from) return all;
    const { [from]: told, ...rest } = all;
    return { ...rest, [finding.id]: { ...told!, openedAt: finding.startedAt, subjects: subjectsOf(finding) } };
  }, log);
}

/** 답을 들었다고 적어 둔다. 답이 풀리면 곧바로 다시 알리기 위해서다. 다른 문제에 가려진 동안 답한 것도 적는다. */
const withAnswers = (log: Log, state: EngineState): Log => Object.fromEntries(Object.entries(log).map(([id, told]) =>
  [id, state[id]?.finding?.acknowledgedAt ? { ...told, isAcknowledged: true } : told]));

/** findings는 visibleFindings의 결과다. 다른 문제가 덮은 것은 알리지 않는다. */
export function notices(rules: Rule[], state: EngineState, findings: Finding[], log: Log, now: number): { send: Notice[]; log: Log } {
  const next: Log = withAnswers(inherited(rules, state, findings, log, now), state);
  const send: Notice[] = [];
  for (const finding of findings) {
    const rule = rules.find((one) => one.id === finding.ruleId);
    if (!rule) continue;
    const told = next[finding.id];
    const kind = kindOf(finding, rule, told, state[finding.id], now);
    if (kind) {
      const { id, startedAt, severity } = finding;
      send.push({ kind, findingId: id, openedAt: startedAt, severity, dedupeKey: `${id}|${startedAt}|${kind}|${now}` });
      next[id] = { openedAt: startedAt, at: now, kind, severity, subjects: subjectsOf(finding), isAcknowledged: false };
    }
  }
  return { send, log: next };
}

// ── 보내기의 실패(9-1, 9-6) ──────────────────────────────────

const RETRY_SEC = [30, 120, 600, 1800, 3600];
/** 이보다 늦은 "문제가 생겼어요"는 보내지 않고, 지금 상태로 다시 판단한다. */
const TOO_LATE_SEC = 6 * 3600;

export type Delivery = { result: "sent" } | { result: "retry"; afterSec: number } | { result: "dropped"; brokenChannel: boolean };

/** status: HTTP 응답 코드. 인터넷이 끊겼거나 답이 없으면 null. attempts: 이번까지 보낸 횟수 */
export function deliveryOf(status: number | null, attempts: number, ageSec: number, retryAfterSec: number | null = null): Delivery {
  if (status !== null && status >= 200 && status < 300) return { result: "sent" };
  if (status !== null && [401, 403, 404, 410].includes(status)) return { result: "dropped", brokenChannel: true };
  if (status !== null && status >= 400 && status < 500 && ![408, 429].includes(status)) return { result: "dropped", brokenChannel: false };
  if (ageSec > TOO_LATE_SEC) return { result: "dropped", brokenChannel: false };
  return { result: "retry", afterSec: retryAfterSec ?? RETRY_SEC[Math.min(attempts, RETRY_SEC.length) - 1]! };
}

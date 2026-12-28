// 타임라인(H-5). 수집한 사건과 문제를 시간순으로 늘어놓는다. 새것이 위로 온다.

import type { Message } from "../../../docs/stage1/contracts/common.ts";
import type { MonitorEvent } from "../../../docs/stage1/contracts/ingest.ts";
import type { Finding, TimelineEntry } from "../../../docs/stage1/contracts/screen.ts";
import { NO_PAST, type Past } from "./past.ts";
import { stepKey, type Steps } from "./steps.ts";
import { byText, seconds, type World } from "./world.ts";

/** 예전에 연결됐던 배포가, 다른 배포를 사이에 두고 다시 연결됐으면 되돌리기다(8-6). */
function isRollback(event: MonitorEvent, all: MonitorEvent[]): boolean {
  if (event.kind !== "deployment.live") return false;
  const earlier = all.filter((one) => one.kind === event.kind && one.target === event.target && seconds(one.at) < seconds(event.at));
  const first = earlier.findIndex((one) => one.sourceId === event.sourceId);
  return first >= 0 && earlier.slice(first + 1).some((one) => one.sourceId !== event.sourceId);
}

function fromEvent(event: MonitorEvent, all: MonitorEvent[]): TimelineEntry {
  const { id, kind, at, endAt, target, severity, message } = event;
  return { id, kind, at, endAt, target, severity, message: isRollback(event, all) ? { key: "event.deployment.rolled_back" } : message, findingId: null, openedAt: null };
}

/** 심해진 줄은 늘 같은 말로 적는다. 어느 등급이 됐는지는 줄의 표시(severity)가 보여 준다. */
const worse = (title: Message): Message => ({ key: "event.finding.worse", params: { title: { type: "message", value: title } } });

/** 한 줄은 그때 맞던 말을 적는다. 열릴 때의 제목과 심각도를 그대로 두고, 더 심해지면 그때의 줄을 따로 적는다. 끝난 줄은 가장 높았던 심각도로 적는다. */
function fromFinding(finding: Finding, steps: Steps): TimelineEntry[] {
  const base = { endAt: null, target: finding.targets[0]!, severity: finding.peakSeverity, findingId: finding.id, openedAt: finding.startedAt };
  const known = steps[stepKey(finding)] ?? [{ at: finding.startedAt, severity: finding.peakSeverity, title: finding.title }];
  const opened = known.map(({ at, severity, title }, i): TimelineEntry =>
    ({ ...base, id: `${i ? `worse-${severity}` : "opened"}:${stepKey(finding)}`, kind: "finding.opened", at, severity, message: i ? worse(title) : title }));
  if (finding.status !== "resolved") return opened;
  const message = finding.recovery ?? { key: "event.finding.closed", params: { title: { type: "message" as const, value: finding.title } } };
  return [...opened, { ...base, id: `resolved:${stepKey(finding)}`, kind: "finding.resolved", at: finding.resolvedAt!, message }];
}

export interface Remembered {
  /** 문제가 열리고 심해질 때마다 적어 둔 것(steps.ts). 없는 문제는 지금 아는 것으로 한 줄만 적는다. */
  steps?: Steps;
  /** Problems that no state points to any more (past.ts). */
  past?: Pick<Past, "findings" | "steps">;
  /** 읽지 못한 시간(unread.ts의 unreadEntries) */
  unread?: TimelineEntry[];
}

export function timelineOf(world: World, findings: Finding[], now: number, { steps = {}, past = NO_PAST, unread = [] }: Remembered = {}): TimelineEntry[] {
  const events = world.events.filter((event) => seconds(event.at) <= now).toSorted((a, b) => seconds(a.at) - seconds(b.at));
  return [...events.map((event) => fromEvent(event, events)), ...unread, ...findings.flatMap((finding) => fromFinding(finding, steps)), ...past.findings.flatMap((finding) => fromFinding(finding, past.steps))]
    .toSorted((a, b) => seconds(b.at) - seconds(a.at) || byText(a.id, b.id));
}

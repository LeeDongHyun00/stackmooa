// 타임라인(H-5). 수집한 사건과 문제를 시간순으로 늘어놓는다. 새것이 위로 온다.

import type { MonitorEvent } from "../../../docs/stage1/contracts/ingest.ts";
import type { Finding, TimelineEntry } from "../../../docs/stage1/contracts/screen.ts";
import { seconds, type World } from "./world.ts";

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

function fromFinding(finding: Finding): TimelineEntry[] {
  const base = { endAt: null, target: finding.targets[0]!, severity: finding.peakSeverity, findingId: finding.id, openedAt: finding.startedAt };
  const opened: TimelineEntry = { ...base, id: `opened:${finding.id}@${finding.startedAt}`, kind: "finding.opened", at: finding.startedAt, message: finding.title };
  if (finding.status !== "resolved") return [opened];
  const message = finding.recovery ?? { key: "event.finding.closed", params: { title: { type: "message" as const, value: finding.title } } };
  return [opened, { ...base, id: `resolved:${finding.id}@${finding.startedAt}`, kind: "finding.resolved", at: finding.resolvedAt!, message }];
}

export function timelineOf(world: World, findings: Finding[], now: number): TimelineEntry[] {
  const events = world.events.filter((event) => seconds(event.at) <= now).toSorted((a, b) => seconds(a.at) - seconds(b.at));
  return [...events.map((event) => fromEvent(event, events)), ...findings.flatMap(fromFinding)]
    .toSorted((a, b) => seconds(b.at) - seconds(a.at) || a.id.localeCompare(b.id));
}

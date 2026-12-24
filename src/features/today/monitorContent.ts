// "마지막 확인"(H-4)에 무엇을 어떤 말로 보일지. 생김새는 모른다.

import type { HomeSnapshot, MonitorStatus, OffGap } from "../../../docs/stage1/contracts/screen.ts";
import type { Speech, TextKey } from "../../i18n/texts.ts";
import { ago } from "../node/stamp.ts";
import { placeState } from "../state/placeState.ts";

/** 새 값이 이만큼 오지 않으면 모름이다. 엔진의 STALE_FLOOR_SEC과 같다. */
export const STALE_SEC = 600;

export interface MonitorContent {
  /** 못 보는 것이 있거나 새 값이 오래 오지 않았다. 다 보고 있으면 거짓이고, 그때는 경고처럼 보이지 않아야 한다. */
  isBlind: boolean;
  /** 언제 마지막으로 확인했는지 */
  when: string;
  /** 몇 가지를 못 보는지 */
  blind: string | null;
  off: string | null;
  /** 눌렀을 때 맨 먼저 하는 말 */
  notes: string[];
  places: { id: string; kind: string; name: string; reason: string | null }[];
  gap: { lines: string[]; findings: { key: string; title: string }[] } | null;
  alerts: string[];
  counts: { key: string; name: string; value: string }[];
}

const count = (value: number) => ({ count: { type: "count" as const, value } });

/** 지금 볼 수 없는 곳. 돌과 같은 함수로 정해 흐름도와 어긋나지 않는다. */
function placesOf({ nodes, states }: HomeSnapshot, { t, nameOf }: Speech): MonitorContent["places"] {
  return nodes.filter((one) => one.presence !== "absent").flatMap(({ id, kind }) => {
    const state = states.find((one) => one.target === id);
    return placeState(kind, state).mark === "unknown" ? [{ id, kind, name: nameOf(id), reason: state?.reason ? t(`reason.${state.reason}`) : null }] : [];
  });
}

function gapOf({ from, to, backfill, findings, unseen }: OffGap, asOf: string, { t, say, nameOf }: Speech): MonitorContent["gap"] {
  const duration = ago(Date.parse(from), to);
  if (!duration) return null;
  const back = ago(Date.parse(to), asOf);
  return {
    lines: [
      back ? t("today.off_long", { duration, ago: back }) : t("today.off", { duration }),
      t(`today.backfill.${backfill}`),
      ...(unseen.length > 0 ? [t("today.unseen", { places: { type: "text", value: unseen.map(nameOf).join(", ") } })] : []),
    ],
    findings: findings.map((one) => ({ key: `${one.id} ${one.startedAt}`, title: say(one.title) })),
  };
}

function alertsOf({ clockSkewSec, brokenChannels, learningDaysLeft }: MonitorStatus, { t, say }: Speech): string[] {
  return [
    ...brokenChannels.map(({ kind, problem }) => `${t("today.broken_channel", { channel: { type: "text", value: t(`today.channel.${kind}`) } })}. ${say(problem)}`),
    ...(clockSkewSec === null ? [] : [t(clockSkewSec > 0 ? "today.clock_fast" : "today.clock_slow", { duration: { type: "duration", value: Math.abs(clockSkewSec) } })]),
    ...(learningDaysLeft === null ? [] : [t("today.learning", { days: { type: "days", value: learningDaysLeft } })]),
  ];
}

const COUNTED: [keyof MonitorStatus["counts"], TextKey][] = [
  ["on", "reading.ok"], ["unavailable", "reading.unavailable"], ["needsSetup", "capability.needs_setup"], ["unsupported", "capability.unsupported"], ["notApplicable", "capability.not_applicable"],
];

export function monitorContent(snapshot: HomeSnapshot, speech: Speech): MonitorContent {
  const { t } = speech;
  const { monitor, asOf } = snapshot;
  const { lastCheckedAt, counts, offGap } = monitor;
  const duration = lastCheckedAt === null ? null : ago(Date.parse(lastCheckedAt), asOf);
  const isLate = duration !== null && duration.value > STALE_SEC;
  const places = placesOf(snapshot, speech);
  const off = offGap && ago(Date.parse(offGap.from), offGap.to);
  // 모두 읽고 있다는 말은 못 보는 것이 하나도 없고, 확인한 지 오래되지 않았을 때만 한다.
  const isAllRead = lastCheckedAt !== null && !isLate && counts.unavailable === 0 && places.length === 0;
  return {
    isBlind: counts.unavailable > 0 || places.length > 0 || lastCheckedAt === null || isLate,
    when: lastCheckedAt === null ? t("today.not_yet") : duration ? t("ui.last_checked", { duration }) : t("today.checked_now"),
    blind: counts.unavailable > 0 ? t("today.blind", count(counts.unavailable)) : null,
    off: off && t("today.off", { duration: off }),
    notes: [
      ...(isLate ? [t("today.late", { duration: { type: "duration", value: STALE_SEC } })] : []),
      ...(counts.unavailable > 0 ? [t("today.unread_only", count(counts.unavailable))] : []),
      ...(isAllRead ? [t("today.all_read")] : []),
    ],
    places,
    gap: offGap && gapOf(offGap, asOf, speech),
    alerts: alertsOf(monitor, speech),
    // 숫자가 0인 줄은 적지 않는다.
    counts: COUNTED.filter(([key]) => counts[key] > 0).map(([key, name]) => ({ key, name: t(name), value: t("today.counts_unit", count(counts[key])) })),
  };
}

// 추세 하나를 보일 글로 바꾼다. 어떻게 그릴지는 Trends와 TrendGraph가 정한다.

import type { Trend } from "../../../docs/stage1/contracts/screen.ts";
import type { Speech } from "../../i18n/texts.ts";
import { ago, readAt, type Stamp } from "./stamp.ts";
import { growthOf, isWithinDay, type TrendView, viewOf } from "./trendView.ts";

const DAY = 86400;

export interface GraphContent {
  values: Trend["values"];
  view: TrendView;
  /** 그림을 보지 못하는 사람이 듣는 말 */
  label: string;
  top: string;
  from: string;
  to: string;
  step: string;
}

export interface TrendContent {
  metric: string;
  name: string;
  isEstimated: boolean;
  isUnread: boolean;
  value: string;
  /** 어느 동안의 값이고 언제 읽었는지(10-7) */
  period: (string | Stamp)[];
  usual: string | null;
  growth: string | null;
  /** 한 번 읽은 값에는 흐름이 없어 null이다. */
  graph: GraphContent | null;
}

/** 화면의 시각과, 자세한 값을 받은 때. 새 값을 받지 못하는 동안 둘이 벌어진다. */
export interface Clock {
  asOf: string;
  receivedAt: string;
  /** 새 값을 받지 못해 앞의 값을 보이고 있다. */
  isOld: boolean;
}

function valueOf({ t, show }: Speech, { metric, current }: Trend, { readUntil }: TrendView, { asOf }: Clock): string {
  if (current === null) return t("health.unknown");
  if (!metric.endsWith(".age_hours")) return show(current);
  // 얼마나 지났는지는 읽은 때부터 잰 값이다. 읽은 지 오래됐으면 지금부터 잰 것처럼 말하지 않는다.
  return t(readUntil !== null && ago(readUntil, asOf) ? "node_card.age_when_read" : "node_card.ago", { duration: current });
}

function periodOf(speech: Speech, { windowSec, current }: Trend, { readUntil, isSlow, isCut }: TrendView, { asOf, receivedAt, isOld }: Clock): (string | Stamp)[] {
  const { t } = speech;
  const isRegular = !isSlow && !isCut;
  return [
    ...(windowSec === null ? [] : [t("card.over", { duration: { type: "duration", value: windowSec } })]),
    ...(windowSec === null && isRegular && !isOld && current !== null ? [t("ui.now")] : []),
    ...(isRegular && isOld ? [readAt(speech, Date.parse(receivedAt), asOf)] : []),
    ...(isSlow && readUntil !== null ? [readAt(speech, readUntil, asOf)] : []),
    ...(!isSlow && isCut && readUntil !== null ? [t("node_card.read_until", { time: { type: "time", value: new Date(readUntil).toISOString() } })] : []),
  ];
}

function growthText({ t, show }: Speech, { perDay }: Trend): string | null {
  const growth = growthOf(perDay, show);
  if (!growth) return null;
  if (growth.way === "flat") return t("node_card.flat");
  // 19%에서 0.1% 늘었다고 하면 19%의 0.1%로 읽힌다.
  const amount = growth.by.type === "percent" ? t("node_card.points", { amount: { type: "text", value: show(growth.by).replace("%", "") } }) : show(growth.by);
  return t(`node_card.${growth.way}`, { amount: { type: "text", value: amount } });
}

function edgeOf({ t, show }: Speech, view: TrendView, at: number, asOf: string): string {
  if (isWithinDay(view)) return show({ type: "time", value: new Date(at).toISOString() });
  const past = ago(at, asOf);
  if (!past) return t("ui.now");
  // "7일 1시간 전"처럼 적으면 좁은 축에서 두 끝이 겹친다.
  return t("node_card.ago", { duration: past.value > DAY ? { ...past, value: Math.floor(past.value / DAY) * DAY } : past });
}

function graphOf(speech: Speech, { values, stepSec }: Trend, view: TrendView, asOf: string): GraphContent | null {
  if (values.length < 2) return null;
  const { t, show } = speech;
  const text = (value: string) => ({ type: "text" as const, value });
  const [from, to] = [edgeOf(speech, view, view.from, asOf), edgeOf(speech, view, view.to, asOf)];
  const ends = { from: text(from), to: text(to) };
  const range = view.low === null || view.high === null
    ? t("node_card.graph_empty", ends)
    : [t("node_card.graph", { ...ends, low: text(show(view.paramOf(view.low))), high: text(show(view.paramOf(view.high))) }), ...(view.hasGap ? [t("node_card.graph_gap")] : [])].join(". ");
  return { values, view, label: range, top: show(view.paramOf(view.top)), from, to, step: t("node_card.steps", { duration: { type: "duration", value: stepSec } }) };
}

export function trendContent(speech: Speech, trend: Trend, clock: Clock): TrendContent {
  const { t, say } = speech;
  const view = viewOf(trend);
  return {
    metric: trend.metric,
    name: say(trend.label),
    isEstimated: trend.quality === "estimated",
    isUnread: trend.current === null,
    value: valueOf(speech, trend, view, clock),
    period: periodOf(speech, trend, view, clock),
    usual: trend.usual && t("node_card.usual", { value: trend.usual }),
    growth: growthText(speech, trend),
    graph: graphOf(speech, trend, view, clock.asOf),
  };
}

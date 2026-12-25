// The words of one trend

import type { Trend } from "../../../docs/stage1/contracts/screen.ts";
import type { Speech } from "../../i18n/texts.ts";
import { ago, readAt, type Stamp } from "./stamp.ts";
import { growthOf, isWithinDay, type TrendView, viewOf } from "./trendView.ts";

const DAY = 86400;

export interface GraphContent {
  values: Trend["values"];
  view: TrendView;
  /** For those who cannot see the picture */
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
  /** Over which time, and when it was read (10-7) */
  period: (string | Stamp)[];
  usual: string | null;
  growth: string | null;
  /** Null for a value that was read only once */
  graph: GraphContent | null;
}

/** Time of the screen, and when the details came. They drift apart while no new details arrive. */
export interface Clock {
  asOf: string;
  receivedAt: string;
  /** New values did not come, the ones before are shown. */
  isOld: boolean;
}

function valueOf({ t, show }: Speech, { metric, current }: Trend, { readUntil }: TrendView, { asOf }: Clock): string {
  if (current === null) return t("health.unknown");
  if (!metric.endsWith(".age_hours")) return show(current);
  // An age counts back from when it was read. Read long ago, it must not sound as if it counted from now.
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
  // "Up 0.1 % from 19 %" would be read as 0.1 % of 19 %.
  const amount = growth.by.type === "percent" ? t("node_card.points", { amount: { type: "text", value: show(growth.by).replace("%", "") } }) : show(growth.by);
  return t(`node_card.${growth.way}`, { amount: { type: "text", value: amount } });
}

function edgeOf({ t, show }: Speech, view: TrendView, at: number, asOf: string): string {
  if (isWithinDay(view)) return show({ type: "time", value: new Date(at).toISOString() });
  const past = ago(at, asOf);
  if (!past) return t("ui.now");
  // "7 days 1 hour ago" would make both ends of the axis overlap.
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

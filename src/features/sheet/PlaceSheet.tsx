import { useMemo } from "react";
import type { HomeSnapshot, TargetDetail, Trend } from "../../../docs/stage1/contracts/screen.ts";
import type { TextKey } from "../../i18n/texts.ts";
import { useSpeech } from "../../i18n/texts.ts";
import { call } from "../../ipc/client.ts";
import { placesOf } from "../flow/places.ts";
import { isBlind, type RoadContent, roadsOf } from "../flow/roads.ts";
import { hourContent } from "../lead/answer.ts";
import { Bars, HourChart } from "../lead/Charts.tsx";
import { keyOf, sortFindings } from "../lead/findings.ts";
import { detailSections, type Section } from "../node/content.ts";
import type { Stamp } from "../node/stamp.ts";
import { type TrendContent } from "../node/trendContent.ts";
import { useDetail } from "../node/useDetail.ts";
import { useCommand } from "../lead/useCommand.ts";
import { StateMark } from "../state/StateMark.tsx";
import { Refused } from "../lead/Refused.tsx";
import { Sheet } from "./Sheet.tsx";
import { Away, Told } from "./Told.tsx";

export interface OpenedProps { serviceId: string; snapshot: HomeSnapshot; id: string; onClose: () => void }

/** Drawn in the colour of failures. A refused request is a normal answer. */
const FAILED = new Set(["http.server_errors", "http.timeouts", "db.errors"]);
/** Failed requests are part of the requests, so they share one scale with them. An error of the database is none. */
const isPartOfRequests = (metric: string): boolean => FAILED.has(metric) && metric.startsWith("http.");
/** In a chart of 32 px, one failure is this high in its 60 units. */
const LEAST = 5;

const When = ({ stamp }: { stamp: Stamp | string }) => (typeof stamp === "string" ? <span>{stamp}</span> : <time dateTime={stamp.at}>{stamp.text}</time>);

function Roads({ title, note, roads, end }: { title: string; note?: string; roads: RoadContent[]; end: "from" | "to" }) {
  const { nameOf } = useSpeech();
  if (roads.length === 0) return null;
  return (
    <>
      <h3>{title}{note && <span>{note}</span>}</h3>
      {roads.map((one) => (
        <p key={one.id} className="road-line" data-tone={one.sign === "failing" || one.sign === "slow" ? one.sign : "plain"}>
          <span>{nameOf(one[end])}{one.assumed && <small> {one.assumed}</small>}</span>
          <b>{[one.volume, one.label.find((line) => line.isLoud)?.text ?? (one.sign === "slow" && one.latency)].filter(Boolean).join(" · ")}</b>
        </p>
      ))}
    </>
  );
}

function TrendLine({ content: { name, value, period, usual, growth, graph, isUnread, isEstimated, metric }, all }: { content: TrendContent; all: Trend[] }) {
  const { t } = useSpeech();
  const isFailed = FAILED.has(metric);
  const own = all.find((one) => one.metric === metric);
  const requests = isPartOfRequests(metric) ? all.find((one) => one.metric === "http.requests" && one.start === own?.start && one.stepSec === own.stepSec && one.values.length === own.values.length) : undefined;
  // A step whose failures are unknown stays empty. Its requests alone would look like a step without failures.
  const behind = graph?.values.map((one, i) => (isFailed ? (one === null ? null : requests?.values[i] ?? null) : one)) ?? [];
  return (
    <div className="trend" data-unread={isUnread} data-graph={graph !== null}>
      <span className="trend-name">{name}{isEstimated && ` (${t("ui.estimated")})`}</span>
      <strong>{value}</strong>
      <span className="trend-note">{period.map((one, i) => <When key={i} stamp={one} />)}{usual && <span>{usual}</span>}{growth && <span>{growth}</span>}</span>
      {graph && (
        <figure aria-label={`${name}. ${graph.label}`}>
          <Bars values={behind} failed={isFailed ? graph.values : undefined} usual={isFailed ? null : graph.view.usual} least={LEAST} />
          <figcaption className="chart-axis"><span>{graph.from}</span>{/* The note beside it already says when a slow value was read last. */}{!graph.view.isSlow && <span>{graph.to}</span>}</figcaption>
        </figure>
      )}
    </div>
  );
}

function Details({ section, detail }: { section: Section; detail: TargetDetail }) {
  const { t } = useSpeech();
  switch (section.type) {
    case "trends":
      return <><h3>{t("node_card.trends")}</h3>{section.rows.map((one) => <TrendLine key={one.metric} content={one} all={detail.trends} />)}{section.gapNote && <p className="hint">{section.gapNote}</p>}</>;
    case "watching":
      return (
        <>
          <h3>{section.title}{section.unread && <span>{section.unread}</span>}</h3>
          <ul className="watched">{section.rows.map((one) => <li key={one.key} data-unread={one.isUnread}><b>{one.name}</b><span>{one.word}</span>{one.notes.map((note) => <small key={note}>{note}</small>)}</li>)}</ul>
        </>
      );
    case "list":
      return (
        <>
          <h3>{section.title}{section.readAt && <When stamp={section.readAt} />}</h3>
          {section.note && <p className="hint">{section.note}</p>}
          {section.groups.map((one) => <details key={one.key}><summary>{one.level && <small>{one.level} </small>}{one.title}</summary><ul>{one.subjects.map((subject) => <li key={subject}><code>{subject}</code></li>)}</ul></details>)}
          {section.levelNote && <p className="hint">{section.levelNote}</p>}
        </>
      );
    case "facts":
      return <><h3>{t("node_card.facts")}</h3>{section.rows.map((one) => <p key={one.key} className="road-line"><span>{one.name}{one.readAt && <small> <When stamp={one.readAt} /></small>}</span><b>{one.value}</b></p>)}</>;
    case "nothing":
      return <p className="hint">{t("node_card.nothing")}</p>;
    case "console":
      return <Console url={section.url} />;
  }
}

function Console({ url }: { url: string }) {
  const { t } = useSpeech();
  const { error, run } = useCommand();
  return <><button type="button" className="home-second" onClick={() => run(() => call("link_open", { url }))}>{t("node_card.console")}</button><Refused error={error} /></>;
}

/** One place: what it is, how it is, what comes and goes, and every value that is read there */
export function PlaceSheet({ serviceId, snapshot, id, onClose }: OpenedProps) {
  const speech = useSpeech();
  const { t, say, nameOf } = speech;
  const { detail, receivedAt, error, isRetrying, retry } = useDetail(serviceId, id, snapshot.asOf);
  const place = useMemo(() => placesOf(snapshot, isBlind(snapshot), speech).find((one) => one.id === id), [snapshot, speech, id]);
  const roads = useMemo(() => roadsOf(snapshot, speech), [snapshot, speech]);
  if (!place) return null;
  const { open, away } = sortFindings(snapshot);
  const isHere = (one: { targets: string[] }): boolean => place.kind !== "client" && one.targets.includes(id);
  const problems = open.filter(isHere);
  const hour = snapshot.glance.hour?.place === id && problems.length === 0 ? hourContent(snapshot.glance.hour, speech) : null;
  const clock = { asOf: snapshot.asOf, receivedAt, isOld: error !== null };
  const isTold = problems.some((one) => say(one.title) === place.summary);
  return (
    <Sheet title={place.kind === "supabase.data_api" ? t("home.data_api_opened") : nameOf(id)} onClose={onClose}>
      <p className="hint">{t(`node_hint.${place.kind}` as TextKey)}</p>
      {place.word && problems.length === 0 && <p className="meta">{place.mark && <StateMark mark={place.mark} tone={place.tone} />}<b>{place.word}</b></p>}
      {!isTold && <p className="summary">{place.summary}</p>}
      {place.reason && <p className="hint">{place.reason}</p>}
      {problems.map((one) => <Told key={keyOf(one)} serviceId={serviceId} snapshot={snapshot} finding={one} />)}
      {hour && <HourChart hour={hour} />}
      <Roads title={t("home.requests_in")} note={t("flow.window", { duration: { type: "duration", value: roads.find((one) => one.to === id)?.windowSec ?? 300 } })} roads={roads.filter((one) => one.to === id)} end="from" />
      <Roads title={t("home.requests_out")} roads={roads.filter((one) => one.from === id)} end="to" />
      {detail?.notes?.map((one) => <p key={one.key} className="hint">{say(one)}</p>)}
      {error && <div className="unread"><p>{detail ? t("node_card.old_values", { duration: { type: "duration", value: Math.max(0, (Date.parse(snapshot.asOf) - Date.parse(receivedAt)) / 1000) } }) : t("node_card.unread_details")}</p><Refused error={error} /><button type="button" className="home-second" aria-disabled={isRetrying} onClick={isRetrying ? undefined : retry}>{t("action.retry")}</button></div>}
      {!detail && !error && <p className="hint">{t("node_card.loading")}</p>}
      {detail && detailSections(detail, clock, speech).map((one, i) => <Details key={`${one.type} ${i}`} section={one} detail={detail} />)}
      <Away serviceId={serviceId} findings={away.filter(isHere)} />
    </Sheet>
  );
}

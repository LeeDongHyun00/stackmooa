import { Fragment } from "react";
import type { SignsOfLife } from "../../../docs/stage1/contracts/life.ts";
import type { Finding, HomeSnapshot, TimelineEntry } from "../../../docs/stage1/contracts/screen.ts";
import { useSpeech } from "../../i18n/texts.ts";
import { keyOf, sortFindings } from "../lead/findings.ts";
import { StateMark } from "../state/StateMark.tsx";
import { dayOf, isSameDay } from "../words/day.ts";
import { Rows } from "../words/Rows.tsx";
import { lifeRows } from "./life.ts";

/** Wherever a deployment stands beside a problem, it also says that nobody knows whether it was the cause. */
const isSuspected = ({ findings }: HomeSnapshot, { id, kind }: TimelineEntry): boolean =>
  kind.startsWith("deployment") && findings.some((one) => one.doubt !== null && one.relatedEventIds.includes(id));

/** What can wait, but not for ever. Questions have a page of their own. */
const isSoon = ({ nature, question, severity }: Finding): boolean => nature === "preventive" && question === null && severity !== "critical";

function Events({ snapshot, events }: { snapshot: HomeSnapshot; events: TimelineEntry[] }) {
  const { t, say, show, nameOf } = useSpeech();
  return (
    <ol className="nw-events">
      {events.map((one) => (
        <li key={one.id}>
          <time dateTime={one.at}>{show({ type: "time", value: one.at })}</time>
          <StateMark mark={one.severity} label={t(`severity.${one.severity}`)} />
          <p>{say(one.message)} <span>{nameOf(one.target)}</span>{isSuspected(snapshot, one) && <span> · {t("page.maybe_cause")}</span>}</p>
        </li>
      ))}
    </ol>
  );
}

/** Everything of today, the newest first, and then the days before under their dates. Beside it: what people did, and what comes next. */
export function TodayPage({ snapshot, life }: { snapshot: HomeSnapshot; life: SignsOfLife | null }) {
  const speech = useSpeech();
  const { t, say, locale } = speech;
  const { timeline, asOf } = snapshot;
  const today = timeline.filter((one) => isSameDay(one.at, asOf));
  const days = [...new Set(timeline.filter((one) => !today.includes(one)).map((one) => dayOf(one.at, locale)))];
  const soon = sortFindings(snapshot).open.filter(isSoon);
  return (
    <div className="nw-page nw-two">
      <section>
        <h1 tabIndex={-1}>{t("ui.timeline")}</h1>
        {today.length === 0 && <p className="nw-lead">{t("ui.no_events")}</p>}
        {today.length > 0 && <Events snapshot={snapshot} events={today} />}
        {days.map((day) => <Fragment key={day}><h2>{day}</h2><Events snapshot={snapshot} events={timeline.filter((one) => !today.includes(one) && dayOf(one.at, locale) === day)} /></Fragment>)}
      </section>
      {(life || soon.length > 0) && (
        <aside>
          {life && <><h2>{t("life.title")}</h2><Rows rows={lifeRows(life, asOf, speech)} /></>}
          {soon.length > 0 && <><h2>{t("ui.todo")}</h2><ul className="nw-soon">{soon.map((one) => <li key={keyOf(one)}><strong>{say(one.title)}</strong><span>{say(one.impact)}</span></li>)}</ul></>}
        </aside>
      )}
    </div>
  );
}

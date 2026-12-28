import type { SignsOfLife } from "../../../docs/stage1/contracts/life.ts";
import type { Finding, HomeSnapshot, TimelineEntry } from "../../../docs/stage1/contracts/screen.ts";
import { useSpeech } from "../../i18n/texts.ts";
import { keyOf, sortFindings } from "../lead/findings.ts";
import { StateMark } from "../state/StateMark.tsx";
import { Rows } from "../words/Rows.tsx";
import { lifeRows } from "./life.ts";

/** Wherever a deployment stands beside a problem, it also says that nobody knows whether it was the cause. */
const isSuspected = ({ findings }: HomeSnapshot, { id, kind }: TimelineEntry): boolean =>
  kind.startsWith("deployment") && findings.some((one) => one.doubt !== null && one.relatedEventIds.includes(id));

/** What can wait, but not for ever. Questions have a page of their own. */
const isSoon = ({ nature, question, severity }: Finding): boolean => nature === "preventive" && question === null && severity !== "critical";

/** Everything of today, the newest first. Beside it: what people did, and what comes next. */
export function TodayPage({ snapshot, life }: { snapshot: HomeSnapshot; life: SignsOfLife | null }) {
  const speech = useSpeech();
  const { t, say, show, nameOf } = speech;
  const { timeline, asOf } = snapshot;
  const soon = sortFindings(snapshot).open.filter(isSoon);
  return (
    <div className="nw-page nw-two">
      <section>
        <h1 tabIndex={-1}>{t("ui.timeline")}</h1>
        {timeline.length === 0 && <p className="nw-lead">{t("ui.no_events")}</p>}
        <ol className="nw-events">
          {timeline.map((one) => (
            <li key={one.id}>
              <time dateTime={one.at}>{show({ type: "time", value: one.at })}</time>
              <StateMark mark={one.severity} label={t(`severity.${one.severity}`)} />
              <p>{say(one.message)} <span>{nameOf(one.target)}</span>{isSuspected(snapshot, one) && <span> · {t("page.maybe_cause")}</span>}</p>
            </li>
          ))}
        </ol>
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

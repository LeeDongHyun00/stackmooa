import type { HomeSnapshot, TimelineEntry } from "../../../docs/stage1/contracts/screen.ts";
import { useSpeech } from "../../i18n/texts.ts";
import { type StateKind, StateMark } from "../state/StateMark.tsx";
import "./today.css";

export interface TodayProps {
  snapshot: HomeSnapshot;
  /** 돌의 카드를 연다. */
  onPick: (target: string) => void;
}

/** 끝난 일은 정상으로 돌아온 것을 확인했을 때만 정상의 표시를 단다. 나머지는 가장 높았던 위험도로 보인다. */
function kindOf({ kind, severity, findingId, openedAt }: TimelineEntry, findings: HomeSnapshot["findings"]): StateKind {
  if (kind !== "finding.resolved") return severity;
  const finding = findings.find((one) => one.id === findingId && one.startedAt === openedAt);
  return finding?.recovery ? "ok" : "closed";
}

/** 오늘 있었던 일(H-5). 최신이 왼쪽이고, 누르면 그 돌의 카드가 열린다. */
export function Today({ snapshot: { timeline, findings, nodes }, onPick }: TodayProps) {
  const { t, say, show } = useSpeech();
  const places = new Set(nodes.filter(({ presence }) => presence !== "absent").map(({ id }) => id));
  return (
    <section className="today">
      <h2 className="today-title">{t("ui.timeline")}</h2>
      {timeline.length === 0 ? <p className="small soft">{t("ui.no_events")}</p> : (
        <ol className="today-list">
          {timeline.map((entry) => {
            const inside = (
              <>
                <span className="today-when small soft"><StateMark kind={kindOf(entry, findings)} />{entry.kind !== "finding.resolved" && <span className="today-state">{t(`severity.${entry.severity}`)}. </span>}<time dateTime={entry.at}>{show({ type: "time", value: entry.at })}</time></span>
                <span className="today-what">{say(entry.message)}</span>
              </>
            );
            return <li key={entry.id}>{places.has(entry.target) ? <button type="button" className="today-entry" onClick={() => onPick(entry.target)}>{inside}</button> : <div className="today-entry">{inside}</div>}</li>;
          })}
        </ol>
      )}
    </section>
  );
}

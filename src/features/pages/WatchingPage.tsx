import { useEffect, useRef } from "react";
import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { useSpeech } from "../../i18n/texts.ts";
import { call } from "../../ipc/client.ts";
import { monitorContent } from "../today/monitorContent.ts";
import { answeredRow } from "../words/facts.ts";
import { Rows } from "../words/Rows.tsx";

/** Once the time while the app was off has been read and the page was left, it need not be told again. */
function useGapSeen(serviceId: string, { monitor: { offGap } }: HomeSnapshot): void {
  const isTold = offGap !== null && offGap.backfill !== "running";
  const last = useRef(isTold);
  useEffect(() => { last.current = isTold; }, [isTold]);
  const opened = useRef(false);
  useEffect(() => {
    opened.current = true;
    return () => {
      opened.current = false;
      // In development React leaves and enters every page once. Only who really left has read it.
      queueMicrotask(() => {
        // Should it fail, the line simply stays and can be read again.
        if (!opened.current && last.current) call("off_gap_seen", { serviceId }).catch(() => undefined);
      });
    };
  }, [serviceId]);
}

/** How the watching itself is going (H-4): what could not be read comes first. */
export function WatchingPage({ serviceId, snapshot }: { serviceId: string; snapshot: HomeSnapshot }) {
  const speech = useSpeech();
  const { t } = speech;
  useGapSeen(serviceId, snapshot);
  const { when, notes, places, gap, alerts, counts } = monitorContent(snapshot, speech);
  return (
    <div className="nw-page nw-two">
      <section>
        <h1 tabIndex={-1}>{t("today.title")}</h1>
        <p className="nw-lead">{[when, ...notes].join(". ")}</p>
        <Rows rows={answeredRow(snapshot, speech)} />
        {places.length > 0 && <><h2>{t("today.blind_places")}</h2><Rows rows={places.map((one) => ({ name: one.name, text: one.reason ?? t("health.unknown") }))} /></>}
        {gap && <><h2>{t("today.found_while_off")}</h2>{gap.lines.map((one) => <p key={one}>{one}</p>)}<ul className="nw-list">{gap.findings.map((one) => <li key={one.key}>{one.title}</li>)}</ul></>}
      </section>
      <aside>
        {alerts.length > 0 && <><h2>{t("today.notes")}</h2>{alerts.map((one) => <p key={one}>{one}</p>)}</>}
        {counts.length > 0 && <><h2>{t("today.counts")}</h2><Rows rows={counts.map(({ name, value }) => ({ name, text: value }))} /></>}
      </aside>
    </div>
  );
}

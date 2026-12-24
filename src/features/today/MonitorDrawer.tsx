import { Drawer } from "../../components/Drawer.tsx";
import { Puck } from "../../design/Puck.tsx";
import { useSpeech } from "../../i18n/texts.ts";
import type { MonitorContent } from "./monitorContent.ts";

interface MonitorDrawerProps {
  content: MonitorContent;
  onClose: () => void;
}

/** 앱이 무엇을 보고 있고 무엇을 못 보는지 */
export function MonitorDrawer({ content: { when, notes, places, gap, alerts, counts }, onClose }: MonitorDrawerProps) {
  const { t } = useSpeech();
  return (
    <Drawer title={t("today.title")} onClose={onClose}>
      <div className="monitor">
        <p className="monitor-when">{when}</p>
        {notes.length + places.length > 0 && (
          <section>
            {notes.map((one) => <p key={one}>{one}</p>)}
            {places.length > 0 && (
              <>
                <h3>{t("today.blind_places")}</h3>
                <ul className="monitor-places">
                  {places.map(({ id, kind, name, reason }) => <li key={id} data-health="unknown"><Puck kind={kind} /><span><b>{name}</b>{reason && <span className="small soft">{reason}</span>}</span></li>)}
                </ul>
              </>
            )}
          </section>
        )}
        {gap && (
          <section>
            {gap.lines.map((one) => <p key={one}>{one}</p>)}
            {gap.findings.length > 0 && <><h3>{t("today.found_while_off")}</h3><ul>{gap.findings.map(({ key, title }) => <li key={key}>{title}</li>)}</ul></>}
          </section>
        )}
        {alerts.length > 0 && <section><h3>{t("today.notes")}</h3><ul>{alerts.map((one) => <li key={one}>{one}</li>)}</ul></section>}
        <section>
          <h3>{t("today.counts")}</h3>
          <dl>{counts.map(({ key, name, value }) => <div key={key}><dt>{name}</dt><dd>{value}</dd></div>)}</dl>
        </section>
      </div>
    </Drawer>
  );
}

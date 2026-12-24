import { type FocusEvent, type ReactNode, useEffect, useId, useRef, useState } from "react";
import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { useSpeech } from "../../i18n/texts.ts";
import { volumeText, waysOf } from "./map.ts";

const Sample = ({ children }: { children: ReactNode }) => <svg viewBox="0 0 34 12" aria-hidden="true">{children}</svg>;
const Dot = ({ x }: { x: number }) => <circle className="flow-key-drop" cx={x} cy={6} r={3.6} />;

/** 그림 읽는 법 */
function Legend() {
  const { t } = useSpeech();
  return (
    <ul className="flow-legend">
      <li><Sample><Dot x={5} /><Dot x={14} /><Dot x={23} /></Sample>{t("ui.legend_volume")}</li>
      <li><Sample><path className="flow-key-line" d="M3 6h12" /><Dot x={21} /></Sample>{t("ui.legend_speed")}</li>
      <li><Sample><path className="flow-key-failed" d="M17 0 23 6 17 12 11 6Z" /></Sample>{t("ui.legend_error")}</li>
      <li><Sample><circle className="flow-key-line" cx={17} cy={6} r={4.6} /></Sample>{t("ui.legend_probe")}</li>
      <li><Sample><path className="flow-key-assumed" d="M2 6h30" /></Sample>{t("ui.legend_assumed")}</li>
    </ul>
  );
}

/** 그림과 같은 내용의 표. 그림에 글자를 두지 못한 길과 실패의 비율도 여기에 있다. */
export function FlowTable({ snapshot }: { snapshot: HomeSnapshot }) {
  const speech = useSpeech();
  const { t, show, nameOf } = speech;
  const ways = waysOf(snapshot);
  const windowSec = Math.max(0, ...ways.map(({ flow }) => flow.windowSec));
  return (
    <table className="flow-table">
      {windowSec > 0 && <caption>{t("flow.window", { duration: { type: "duration", value: windowSec } })}</caption>}
      <thead><tr>{(["from", "to", "volume", "failed", "latency"] as const).map((name) => <th key={name} scope="col">{t(`flow.column.${name}`)}</th>)}</tr></thead>
      <tbody>
        {ways.map(({ edge, from, to, flow }) => {
          const latency = flow.latencyMs === null ? t("flow.unknown") : show({ type: "ms", value: flow.latencyMs });
          return (
            <tr key={edge.id} data-failing={flow.failing}>
              <th scope="row">{nameOf(from.id)}</th>
              <td>{nameOf(to.id)}{edge.evidence === "assumed" && ` (${t("flow.assumed")})`}</td>
              <td>{volumeText(flow, speech)}</td>
              <td className="flow-failed">{flow.errorRatio === null ? t("flow.unknown") : show({ type: "percent", value: flow.errorRatio })}</td>
              <td>{flow.slow ? t("flow.slow", { latency: { type: "text", value: latency } }) : latency}</td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}

type Note = "legend" | "table";
const NOTES = [["legend", "ui.legend"], ["table", "ui.view_table"]] as const;

/** 흐름도 위의 두 단추. 하나를 열면 다른 것은 닫힌다. Esc를 누르거나 초점이 돌로 옮겨 가도 닫혀서 그림을 가리지 않는다. */
export function FlowNotes({ snapshot }: { snapshot: HomeSnapshot }) {
  const { t } = useSpeech();
  const [opened, setOpened] = useState<Note | null>(null);
  const buttons = useRef<Partial<Record<Note, HTMLButtonElement | null>>>({});
  const noteId = useId();
  // Safari는 누른 단추에 초점을 주지 않으므로 문서에서 듣는다. 카드가 열려 있으면 Esc는 카드의 것이다.
  useEffect(() => {
    if (opened === null) return undefined;
    const closeOnEscape = (event: KeyboardEvent): void => {
      if (event.key !== "Escape" || document.querySelector("dialog[open]")) return;
      buttons.current[opened]?.focus();
      setOpened(null);
    };
    document.addEventListener("keydown", closeOnEscape);
    return () => document.removeEventListener("keydown", closeOnEscape);
  }, [opened]);
  const closeOnLeave = ({ currentTarget, relatedTarget }: FocusEvent): void => {
    if (relatedTarget instanceof Node && !currentTarget.contains(relatedTarget)) setOpened(null);
  };
  return (
    <div className="flow-notes" onBlur={closeOnLeave}>
      {NOTES.map(([note, key]) => (
        <button key={note} ref={(button) => { buttons.current[note] = button; }} type="button" className="flow-note-button" aria-expanded={opened === note} aria-controls={opened === note ? noteId : undefined} onClick={() => setOpened(opened === note ? null : note)}>
          {t(key)}
        </button>
      ))}
      {opened !== null && (
        // 좁은 창에서는 안에서 굴려 본다. 키보드로도 굴릴 수 있게 초점을 받는다.
        // oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex
        <section id={noteId} className="flow-note" aria-label={t(opened === "legend" ? "ui.legend" : "ui.view_table")} tabIndex={0}>
          {opened === "legend" ? <Legend /> : <FlowTable snapshot={snapshot} />}
        </section>
      )}
    </div>
  );
}

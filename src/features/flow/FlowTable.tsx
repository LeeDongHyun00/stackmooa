import { type HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { type TextKey, useSpeech } from "../../i18n/texts.ts";
import { StateMark } from "../state/StateMark.tsx";
import { placesOf } from "./places.ts";
import { isBlind, roadsOf } from "./roads.ts";
import "./table.css";

const COLUMNS: TextKey[] = ["flow.column.from", "flow.column.to", "flow.column.volume", "flow.column.failed", "flow.column.latency"];

/** The map in words: the same places and roads, for everyone who would rather read. */
export function FlowTable({ snapshot }: { snapshot: HomeSnapshot }) {
  const speech = useSpeech();
  const { t, nameOf } = speech;
  const blind = isBlind(snapshot);
  const roads = roadsOf(snapshot, speech);
  const unused = snapshot.nodes.filter((one) => one.presence === "absent");
  return (
    // It scrolls, so the keyboard must be able to reach it.
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex
    <section className="tables" aria-label={t("ui.view_table")} tabIndex={0} data-focus="tables">
      <section>
        <h2 id="table-places">{t("ui.parts")}</h2>
        <table aria-labelledby="table-places">
          <tbody>
            {placesOf(snapshot, blind, speech).map(({ id, name, mark, tone, word, summary, reason, hasTodo }) => (
              <tr key={id}>
                <th scope="row">{name}</th>
                <td><span className="table-state">{mark && <StateMark mark={mark} tone={tone} size={16} />}{hasTodo && !mark && <i className="todo-dot" />}{word}</span></td>
                <td>{summary}{hasTodo && <small>{t("ui.todo")}</small>}{reason && <small>{reason}</small>}</td>
              </tr>
            ))}
            {unused.length > 0 && <tr><th scope="rowgroup" colSpan={3}>{t("home.unused")}</th></tr>}
            {unused.map(({ id, kind }) => <tr key={id}><th scope="row">{nameOf(id)}</th><td colSpan={2}>{t(`node_hint.${kind}` as TextKey)}</td></tr>)}
          </tbody>
        </table>
      </section>
      <section>
        <h2 id="table-roads">{t("home.map")}{roads[0] && <span>{t("flow.window", { duration: { type: "duration", value: roads[0].windowSec } })}</span>}</h2>
        <table aria-labelledby="table-roads">
          <thead><tr>{COLUMNS.map((one) => <th key={one} scope="col">{t(one)}</th>)}</tr></thead>
          <tbody>
            {roads.map((one) => (
              <tr key={one.id} data-tone={one.sign}><td>{nameOf(one.from)}</td><td>{nameOf(one.to)}</td><td>{one.volume}{one.assumed && <small>{one.assumed}</small>}</td><td>{one.failed}{one.failedWhere && <small>{one.failedWhere}</small>}</td><td>{one.latency}</td></tr>
            ))}
          </tbody>
        </table>
      </section>
    </section>
  );
}

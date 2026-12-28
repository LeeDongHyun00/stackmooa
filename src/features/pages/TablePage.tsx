import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { type Speech, useSpeech } from "../../i18n/texts.ts";
import { type PlaceContent, placesOf } from "../flow/places.ts";
import { isBlind, type RoadContent, roadsOf } from "../flow/roads.ts";
import { numberOf } from "../lead/answer.ts";
import { StateMark } from "../state/StateMark.tsx";

/** The value before the trouble of a road, by the same function as in the words */
function beforeOf(snapshot: HomeSnapshot, road: string, speech: Speech): string | null {
  const problem = snapshot.flows.find((one) => one.edge === road)?.problem;
  const finding = snapshot.findings.find((one) => one.id === problem?.findingId && one.status === "open");
  const before = finding && numberOf(snapshot, finding, speech)?.compare;
  return before ? `${before.label} ${before.value}` : null;
}

interface PlaceRowsProps {
  snapshot: HomeSnapshot;
  place: PlaceContent;
  /** The roads that lead here. Their numbers are never added up: nobody counted the sum. */
  roads: RoadContent[];
  /** Opens the place. Without it the name is no button. */
  onPlace?: ((id: string) => void) | undefined;
}

function PlaceRows({ snapshot, place, roads, onPlace }: PlaceRowsProps) {
  const speech = useSpeech();
  const { t, nameOf } = speech;
  const { id, name, mark, tone, word, summary, reason, hasTodo } = place;
  const span = Math.max(1, roads.length);
  const small = (text: string | null) => text && <small>{text}</small>;
  const cells = (road: RoadContent | undefined) => road ? (
    <><td>{nameOf(road.from)}{road.assumed && <small>{road.assumed}</small>}</td><td>{road.volume}</td><td data-tone={road.sign === "failing" ? "critical" : undefined}>{road.failed}{small(road.failedWhere)}{road.sign === "failing" && small(beforeOf(snapshot, road.id, speech))}</td><td data-tone={road.sign === "slow" ? "warning" : undefined}>{road.latency}{road.sign === "slow" && small(beforeOf(snapshot, road.id, speech))}</td></>
  ) : <td colSpan={4}>{t("home.road_unknown")}</td>;
  return (
    <tbody>
      <tr>
        <th scope="rowgroup" rowSpan={span}>{onPlace ? <button type="button" onClick={() => onPlace(id)}>{name}</button> : name}</th>
        <td rowSpan={span}><span className="nw-state" data-tone={tone}>{mark && <StateMark mark={mark} tone={tone} size={16} />}{word ?? summary}</span>{hasTodo && <small>{t("ui.todo")}</small>}{reason && <small>{reason}</small>}</td>
        {cells(roads[0])}
      </tr>
      {roads.slice(1).map((one) => <tr key={one.id}>{cells(one)}</tr>)}
    </tbody>
  );
}

/** The map in words, for everyone who would rather read. The same functions speak here and on the map. */
export function TablePage({ snapshot, onPlace }: { snapshot: HomeSnapshot; onPlace?: ((id: string) => void) | undefined }) {
  const speech = useSpeech();
  const { t, nameOf } = speech;
  const roads = roadsOf(snapshot, speech);
  const unused = snapshot.nodes.filter((one) => one.presence === "absent");
  return (
    <div className="nw-page">
      <h1 tabIndex={-1} id="nw-table">{t("ui.view_table")}</h1>
      <p className="nw-lead">{roads[0] && `${t("flow.window", { duration: { type: "duration", value: roads[0].windowSec } })}. `}{t("page.requests_not_people")}</p>
      {/* It scrolls sideways, so the keyboard must be able to reach it. */}
      {/* oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex */}
      <section className="nw-table" tabIndex={0} aria-labelledby="nw-table">
        <table aria-labelledby="nw-table">
          <thead><tr>{(["page.place", "ui.now", "page.asks", "flow.column.volume", "flow.column.failed", "flow.column.latency"] as const).map((one) => <th key={one} scope="col">{t(one)}</th>)}</tr></thead>
          {placesOf(snapshot, isBlind(snapshot), speech).filter((one) => one.kind !== "client").map((one) => <PlaceRows key={one.id} snapshot={snapshot} place={one} roads={roads.filter((road) => road.to === one.id)} onPlace={onPlace} />)}
        </table>
      </section>
      {unused.length > 0 && <p className="nw-soft">{t("home.unused")}: {unused.map((one) => nameOf(one.id)).join(", ")}</p>}
    </div>
  );
}

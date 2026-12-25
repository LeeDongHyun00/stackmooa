import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { type TextKey, useSpeech } from "../../i18n/texts.ts";
import { placesOf } from "../flow/places.ts";
import { isBlind, roadsOf } from "../flow/roads.ts";
import { type SignKind, signShapes } from "../flow/signs.ts";
import { keyOf, sortFindings } from "../lead/findings.ts";
import { StateMark } from "../state/StateMark.tsx";
import { monitorContent } from "../today/monitorContent.ts";
import type { Opened } from "./opened.ts";
import type { OpenedProps } from "./PlaceSheet.tsx";
import { Sheet } from "./Sheet.tsx";
import { Away, Told } from "./Told.tsx";

type Plain = Omit<OpenedProps, "id">;
type Leading = Plain & { onOpen: (target: Opened) => void };

/** One road: what goes, how it comes back */
export function RoadSheet({ snapshot, id, onClose }: OpenedProps) {
  const speech = useSpeech();
  const { t } = speech;
  const road = roadsOf(snapshot, speech).find((one) => one.id === id);
  if (!road) return null;
  const fact = (name: string, value: string, tone = "plain") => <p className="road-line" data-tone={tone}><span>{name}</span><b>{value}</b></p>;
  return (
    <Sheet title={road.name} onClose={onClose}>
      {road.assumed && <p className="meta"><b>{road.assumed}</b></p>}
      <p className="hint">{t("flow.window", { duration: { type: "duration", value: road.windowSec } })}</p>
      {fact(t("flow.column.volume"), road.volume)}
      {fact(t("flow.column.failed"), road.failed, road.sign === "failing" ? "failing" : "plain")}
      {road.failedWhere && <p className="hint">{road.failedWhere}</p>}
      {fact(t("flow.column.latency"), road.latency, road.sign === "slow" ? "slow" : "plain")}
    </Sheet>
  );
}

/** A provider: its places, and what belongs to it but was never used */
export function GroupSheet({ serviceId, snapshot, id, onClose, onOpen }: Leading & { id: string }) {
  const speech = useSpeech();
  const { t, say, nameOf } = speech;
  const { open, away } = sortFindings(snapshot);
  const isHere = (one: { targets: string[] }): boolean => one.targets.includes(id);
  const state = snapshot.states.find((one) => one.target === id);
  const problems = open.filter(isHere);
  const isTold = state !== undefined && problems.some((one) => say(one.title) === say(state.summary));
  const unused = snapshot.nodes.filter((one) => one.groupId === id && one.presence === "absent");
  return (
    <Sheet title={nameOf(id)} onClose={onClose}>
      {state && !isTold && <p className="hint">{say(state.summary)}</p>}
      {problems.map((one) => <Told key={keyOf(one)} serviceId={serviceId} snapshot={snapshot} finding={one} />)}
      {placesOf(snapshot, isBlind(snapshot), speech).filter((one) => one.groupId === id).map((one) => (
        <button key={one.id} type="button" className="part" onClick={() => onOpen({ kind: "place", id: one.id })}>{one.mark ? <StateMark mark={one.mark} tone={one.tone} /> : <i />}<b>{one.name}</b><span>{one.word}</span></button>
      ))}
      {unused.length > 0 && <><h3>{t("home.unused")}</h3>{unused.map((one) => <p key={one.id} className="spare">{nameOf(one.id)}</p>)}</>}
      <Away serviceId={serviceId} snapshot={snapshot} findings={away.filter(isHere)} />
    </Sheet>
  );
}

const SAMPLES: [SignKind | "none" | "unsure", TextKey][] = [["ok", "home.guide_answer"], ["failing", "home.guide_failed"], ["slow", "home.guide_slow"], ["lasting", "home.guide_open"], ["none", "home.guide_none"], ["unknown", "home.guide_unknown"], ["unsure", "home.guide_maybe"]];

/** A piece of road, drawn like those on the map */
function Sample({ kind }: { kind: (typeof SAMPLES)[number][0] }) {
  return (
    <svg className="sample flow-picture-like" viewBox="0 0 108 36" aria-hidden="true">
      {kind === "unsure"
        ? <><path className="road-dashes" d="M10 18H98" strokeWidth={22} /><path className="road-inside" d="M10 18H98" strokeWidth={18.6} /></>
        : <><g className="road-under"><path d="M12 18H96" strokeWidth={24.6} /></g><path className="road-bed" data-look={kind === "failing" || kind === "slow" ? kind : "plain"} d="M12 18H96" strokeWidth={22} /></>}
      {kind !== "unsure" && kind !== "none" && <g className="road-sign" data-sign={kind} transform="translate(54 18)">{signShapes(kind, 50).map(({ role, d }) => <path key={d} className={role} d={d} />)}</g>}
    </svg>
  );
}

/** How to read the map: the roads, then what every place does */
export function GuideSheet({ snapshot, onClose }: Plain) {
  const { t, nameOf } = useSpeech();
  return (
    <Sheet title={t("ui.legend")} onClose={onClose}>
      {SAMPLES.map(([kind, words]) => <p key={kind} className="key"><Sample kind={kind} /><span>{t(words)}</span></p>)}
      <dl className="guide">{snapshot.nodes.filter((one) => one.presence !== "absent").map(({ id, kind }) => <div key={id}><dt>{nameOf(id)}</dt><dd>{t(`node_hint.${kind}` as TextKey)}</dd></div>)}</dl>
    </Sheet>
  );
}

/** Where an event leads: to its place, or to its provider. Null when both are gone. */
export function placeOfEvent({ nodes, groups }: HomeSnapshot, target: string): Opened | null {
  if (nodes.some((one) => one.id === target && one.presence !== "absent")) return { kind: "place", id: target };
  return groups.some((one) => one.id === target) ? { kind: "group", id: target } : null;
}

/** Everything of today, the newest first */
export function TodaySheet({ snapshot, onClose, onOpen }: Leading) {
  const { t, say, show, nameOf } = useSpeech();
  return (
    <Sheet title={t("ui.timeline")} onClose={onClose}>
      {snapshot.timeline.length === 0 && <p className="hint">{t("ui.no_events")}</p>}
      {snapshot.timeline.map((one) => {
        const place = placeOfEvent(snapshot, one.target);
        const inside = <><StateMark mark={one.severity} label={t(`severity.${one.severity}`)} /><time dateTime={one.at}>{show({ type: "time", value: one.at })}</time><b>{say(one.message)}<small>{nameOf(one.target)}</small></b></>;
        return place ? <button key={one.id} type="button" className="part past" onClick={() => onOpen(place)}>{inside}</button> : <p key={one.id} className="part past">{inside}</p>;
      })}
    </Sheet>
  );
}

/** Every open problem, when they do not all have a field */
export function ProblemsSheet({ serviceId, snapshot, onClose }: Plain) {
  const { t } = useSpeech();
  const { open } = sortFindings(snapshot);
  return <Sheet title={t("node_card.problems")} onClose={onClose}>{open.map((one) => <Told key={keyOf(one)} serviceId={serviceId} snapshot={snapshot} finding={one} />)}</Sheet>;
}

/** How the watching itself is going (H-4) */
export function MonitorSheet({ snapshot, onClose, onOpen }: Leading) {
  const speech = useSpeech();
  const { t } = speech;
  const { when, notes, places, gap, alerts, counts } = monitorContent(snapshot, speech);
  return (
    <Sheet title={t("today.title")} onClose={onClose}>
      <p className="summary">{when}</p>
      {notes.map((one) => <p key={one} className="hint">{one}</p>)}
      {places.length > 0 && <><h3>{t("today.blind_places")}</h3>{places.map((one) => <button key={one.id} type="button" className="part" onClick={() => onOpen({ kind: "place", id: one.id })}><StateMark mark="unknown" /><b>{one.name}</b><span>{one.reason}</span></button>)}</>}
      {gap && <><h3>{t("today.found_while_off")}</h3>{gap.lines.map((one) => <p key={one}>{one}</p>)}<ul>{gap.findings.map((one) => <li key={one.key}>{one.title}</li>)}</ul></>}
      {alerts.length > 0 && <><h3>{t("today.notes")}</h3>{alerts.map((one) => <p key={one}>{one}</p>)}</>}
      {counts.length > 0 && <><h3>{t("today.counts")}</h3>{counts.map((one) => <p key={one.key} className="road-line"><span>{one.name}</span><b>{one.value}</b></p>)}</>}
    </Sheet>
  );
}

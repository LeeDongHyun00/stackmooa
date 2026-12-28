// The map: every place stands in the ring of its last hour, and roads lead from one to the next.
// The words of the screen stand on the same ground at the top left, and the map goes round them.

import { type CSSProperties, type KeyboardEvent, type ReactNode, useId, useMemo, useRef, useState } from "react";
import type { CountedHour, HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { useSize } from "../../hooks/useSize.ts";
import { useTheme } from "../../hooks/useTheme.ts";
import { type Speech, useSpeech } from "../../i18n/texts.ts";
import type { Point } from "../flow/geometry.ts";
import { hasOpen, placeWords } from "../flow/places.ts";
import { roadWords } from "../flow/roads.ts";
import { isSame, type Opened } from "../sheet/opened.ts";
import { StateMark } from "../state/StateMark.tsx";
import { type TownWords, townWords, weightOf } from "./content.ts";
import { Ground } from "./Ground.tsx";
import { edgesOf, FLAT, ground, PLAZA, ROAD, TALL } from "./path.ts";
import { type Mark, marksOf } from "./route.ts";
import { planOf, type Spot, type TownPlan, wordsRoom } from "./plan.ts";
import { shownHour } from "./ring.ts";
import { Ring } from "./Ring.tsx";
import { photoAt, thingOf } from "./things.ts";
import { Trip } from "./Trip.tsx";
import { useNews } from "./useNews.ts";
import "./town.css";

const FIRST_ROOM = { width: 1280, height: 688 };
/** Half the most width of what is told at the pointer, and the room it needs above */
const [TOLD, TOLD_TALL] = [184, 96];
/** Height of the line that says what "?" means */
const FOOT = 30;

interface TownProps {
  snapshot: HomeSnapshot;
  opened: Opened | null;
  onOpen: (target: Opened) => void;
  /** Headline and rows. They stand at the top left of the map. */
  children: ReactNode;
}
type Target = { kind: "place" | "road"; id: string } | null;
interface PartProps { plan: TownPlan; marks: Mark[]; words: TownWords; opened: Opened | null; onOpen: TownProps["onOpen"]; onPoint: (target: Target) => void }

const middleOf = ([[ax, ay], [bx, by]]: readonly [Point, Point]): Point => [(ax + bx) / 2, (ay + by) / 2];
const isUpright = ([[ax, ay], [bx, by]]: readonly [Point, Point]): boolean => Math.abs(by - ay) > Math.abs(bx - ax);
const lineOf = (line: readonly Point[]): string => line.map(([x, y], i) => `${i === 0 ? "M" : "L"}${x} ${y}`).join("");

function Picture({ plan, marks, words, snapshot }: { plan: TownPlan; marks: Mark[]; words: TownWords; snapshot: HomeSnapshot }) {
  const theme = useTheme();
  const { hours, unread } = snapshot.glance;
  const news = useNews(hours);
  const { R, spots, roads, shared } = plan;
  const ends = roads.flatMap((one) => ({ ...one, content: words.roads.get(one.id)! }));
  const users = spots.find(({ kind }) => kind === "client")?.id;
  const sharing = ends.filter(({ from, isOnStreet }) => from === users && isOnStreet);
  const isMoving = ends.some(({ content }) => content.isCounted) && sharing.some(({ content }) => content.arrows !== null && content.arrows !== "unknown");
  // The site and the database have no hour. What comes from there is as new as its other end, or as another place of the same provider.
  const groupOf = (id: string): string | null | undefined => spots.find((one) => one.id === id)?.groupId;
  const isFresh = (from: string, to: string): boolean => news.has(to) || (!hours.some(({ place }) => place === to) && (news.has(from) || spots.some(({ id, groupId }) => groupId === groupOf(to) && news.has(id))));
  const runs = ({ from, to, content }: (typeof ends)[number]): boolean => content.isCounted && isFresh(from, to);
  const isStreetRunning = sharing.some(runs);
  const painted = useMemo(() => new Set(marks.map(({ id }) => id)), [marks]);
  // Running arrows are drawn anew, so that every new minute lets them run once.
  const keyOf = (id: string, isRunning: boolean): string => (isRunning ? `${id} ${snapshot.asOf}` : id);
  return (
    <svg className="town-picture" aria-hidden="true">
      <Ground plan={plan} painted={painted} places={words.places} roads={words.roads} />
      {shared && isMoving && <Trip key={keyOf("street", isStreetRunning)} road={null} kind="ok" piece={shared} R={R} paint={null} isRunning={isStreetRunning} />}
      {marks.map(({ id, piece }) => {
        const one = ends.find((end) => end.id === id)!;
        const { arrows, paint } = one.content;
        return arrows && <Trip key={keyOf(id, runs(one))} road={id} kind={arrows} piece={piece} R={R} paint={paint} isRunning={runs(one)} />;
      })}
      {spots.filter(({ id, kind }) => kind !== "client" && !words.places.get(id)!.isUnsure).map(({ id, x, y }) => (
        <Ring key={id} x={x} y={y} R={R} hour={hours.find((one) => one.place === id)} plate={words.places.get(id)!.plate} isUnread={unread.some((one) => one.place === id)} readBefore={news.get(id)} />
      ))}
      {spots.toSorted((a, b) => a.y - b.y).map(({ id, kind, x, y }) => {
        const { clay, isUnsure } = words.places.get(id)!;
        return <image key={id} className="town-thing" data-unsure={isUnsure} href={thingOf(kind, clay, theme)} {...photoAt(x, y, R)} />;
      })}
    </svg>
  );
}

function PlaceButton({ spot: { id, x, y, name, nameWidth, nameHeight }, note, plan: { R }, words, opened, onOpen, onPoint }: { spot: Spot; /** What its ring shows, in words */ note: string | undefined } & PartProps) {
  const speech = useSpeech();
  const content = words.places.get(id)!;
  const noteId = useId();
  const target = { kind: "place", id } as const;
  const [width, up, down] = [Math.max(2 * PLAZA * R, 0), TALL * R, PLAZA * R * FLAT];
  return (
    <button type="button" className="town-place" data-focus={`place ${id}`} data-plate={content.plate} data-unsure={content.isUnsure} aria-expanded={isSame(opened, target)} aria-label={placeWords(content, speech)} aria-describedby={note && noteId}
      style={{ left: x - width / 2, top: y - up, width, height: up + down + nameHeight }}
      onClick={() => onOpen(target)} onMouseEnter={() => onPoint(target)} onMouseLeave={() => onPoint(null)} onFocus={() => onPoint(target)} onBlur={() => onPoint(null)}>
      <span className="town-name" style={{ top: up + down, width: nameWidth, height: nameHeight }}>
        {content.mark && <StateMark mark={content.mark} tone={content.tone} size={18} />}
        {content.hasTodo && <i className="todo-dot" />}
        <span>{name}</span>
      </span>
      {note && <span id={noteId} hidden>{note}</span>}
    </button>
  );
}

function RoadButtons({ plan: { R, roads }, marks, words, opened, onOpen, onPoint }: PartProps) {
  const speech = useSpeech();
  return (
    <svg className="town-hits">
      {roads.map(({ id, line }) => {
        const mark = marks.find((one) => one.id === id);
        const target = { kind: "road", id } as const;
        const press = (event: KeyboardEvent): void => {
          if (event.key !== "Enter" && event.key !== " ") return;
          event.preventDefault();
          onOpen(target);
        };
        // Only the piece whose sign speaks of the road answers the pointer. The keyboard reaches every road, and shows the edges of all of it.
        // A button cannot have the shape of a road, so the path is one.
        // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role
        return <g key={id} role="button" tabIndex={0} data-focus={`road ${id}`} aria-expanded={isSame(opened, target)} aria-label={roadWords(words.roads.get(id)!, speech)}
          onClick={() => onOpen(target)} onKeyDown={press} onMouseEnter={() => onPoint(target)} onMouseLeave={() => onPoint(null)} onFocus={() => onPoint(target)} onBlur={() => onPoint(null)}>
          <g transform={`scale(1 ${FLAT})`}>{edgesOf(line.map(ground), ROAD * R, 0.75 * R, PLAZA * R).map((d) => <path key={d} className="shown" d={d} />)}</g>
          {mark && <path className="hit" d={lineOf(mark.piece)} strokeWidth={Math.max(44, ROAD * R)} />}
        </g>;
      })}
    </svg>
  );
}

/** Least height of what can be pressed */
const TARGET = 44;

type Side = "above" | "left" | "right";
/** Where the label of a road stands. `i` counts the labels on the same piece. */
function tagAt({ piece }: Mark, { line, isFar }: TownPlan["roads"][number], end: Spot, start: Spot, i: number, R: number): { side: Side; style: CSSProperties } {
  const [x, y] = middleOf(piece);
  if (!isUpright(piece)) {
    // What leaves a place of the rows is written above the thing. Between two plates a label breaks into lines rather than cover them.
    if (isFar) return { side: "above", style: { left: x, top: y - TALL * R + 4 - i * TARGET } };
    return { side: "above", style: { left: x, top: y - (ROAD * R * FLAT) / 2 - 4, maxWidth: Math.max(64, Math.abs(piece[1][0] - piece[0][0]) + 0.5 * R) } };
  }
  const away = (ROAD * R) / 2 + 8;
  const [top, bottom] = [Math.min(piece[0][1], piece[1][1]), Math.max(piece[0][1], piece[1][1])];
  if (start.kind === "client") {
    // On the way up to the edge functions it stands at the left, since at the right it would seem to speak of the road to the place there.
    if (isFar) return { side: "left", style: { left: x - away, top: bottom - 16 } };
    // Beside the street it stands above the thing next to it.
    return { side: "right", style: { left: x + away, top: Math.max(top + 14, Math.min(y, end.y - TALL * R - 14)) } };
  }
  // Behind the server functions: the first at the right, the second at the left, and none wider than the way to the street.
  const maxWidth = Math.abs((line[2]?.[0] ?? Infinity) - x) - 2 * away;
  const down = Math.floor(i / 2) * TARGET;
  return i % 2 === 0 ? { side: "right", style: { left: x + away, top: y + down, maxWidth } } : { side: "left", style: { left: x - away, top: y + down, maxWidth } };
}

/** What is unusual stands on its road for everyone. Where several roads leave on one piece, each has its own label that opens it. */
function Tags({ plan: { R, roads, spots }, marks, words, onOpen, onPoint }: PartProps) {
  return marks.flatMap((mark) => mark.ids.filter((id) => words.roads.get(id)!.tag !== null).map((id, i) => {
    const { tag, paint } = words.roads.get(id)!;
    const road = roads.find((one) => one.id === id)!;
    const spotOf = (place: string): Spot => spots.find((one) => one.id === place)!;
    const [start, end] = [spotOf(road.from), spotOf(road.to)];
    const target = { kind: "road", id } as const;
    const { side, style } = tagAt(mark, road, end, start, i, R);
    // The road itself is the button for keyboard and screen reader.
    return <button key={id} type="button" tabIndex={-1} aria-hidden="true" className="town-tag" data-road={id} data-paint={paint} data-side={side} style={style}
      onMouseDown={(event) => event.preventDefault()} onClick={() => onOpen(target)} onMouseEnter={() => onPoint(target)} onMouseLeave={() => onPoint(null)}>{road.isFar && start.kind !== "client" ? `${end.name}: ${tag}` : tag}</button>;
  }));
}

/** What the ring of a place shows */
function ringWords(hour: CountedHour | undefined, isUnread: boolean, t: Speech["t"]): string {
  if (!hour) return t(isUnread ? "town.unread" : "town.rim");
  const said = hour.stepSec >= 3600 ? t("town.whole_hour") : t("town.tick", { duration: { type: "duration", value: hour.stepSec } });
  return [isUnread ? t("town.unread") : null, said, isBlindToFailures(hour) ? t("town.failures_unknown") : null].filter((one) => one !== null).join(". ");
}
function isBlindToFailures(hour: CountedHour): boolean {
  const { requests, failed } = shownHour(hour);
  return requests.some((one, i) => one !== null && one > 0 && failed[i] === null);
}

/** What is pointed at says its numbers. A screen reader has them in the name of the button. */
function Told({ target, plan, words, snapshot, width }: { target: Target; plan: TownPlan; words: TownWords; snapshot: HomeSnapshot; width: number }) {
  const { t } = useSpeech();
  if (!target) return null;
  const spot = plan.spots.find(({ id }) => id === target.id);
  const road = plan.roads.find(({ id }) => id === target.id);
  const hour = snapshot.glance.hours.find(({ place }) => place === target.id);
  const content = words.roads.get(target.id);
  const text = road && content ? `${content.name}: ${content.trouble ? `${content.trouble}, ` : ""}${content.volume}`
    : spot && spot.kind !== "client" && !words.places.get(spot.id)?.isUnsure ? ringWords(hour, snapshot.glance.unread.some(({ place }) => place === spot.id), t) : null;
  if (!text) return null;
  const at: Point = spot ? [spot.x, spot.y - TALL * plan.R] : middleOf(road!.sign);
  const y = spot ? at[1] : at[1] - (ROAD * plan.R) / 2;
  return <p className="town-told" aria-hidden="true" data-below={y < TOLD_TALL} style={{ left: Math.max(TOLD, Math.min(width - TOLD, at[0])), top: y < TOLD_TALL ? at[1] + 24 : y }}>{text}</p>;
}

export function Town({ snapshot, opened, onOpen, children }: TownProps) {
  const speech = useSpeech();
  const host = useRef<HTMLElement>(null);
  const lead = useRef<HTMLDivElement>(null);
  const room = useSize(host, FIRST_ROOM);
  const { height: free } = useSize(lead, { width: 0, height: 0 });
  const [pointed, setPointed] = useState<Target>(null);
  const words = useMemo(() => townWords(snapshot, speech), [snapshot, speech]);
  const height = room.height - (words.isAsking ? FOOT : 0);
  // First the words get the width that the map leaves them, then the map goes round the words.
  const wordsWidth = useMemo(() => wordsRoom(words.plan, room.width, height), [words, room.width, height]);
  const plan = useMemo(() => planOf(words.plan, { width: room.width, height, words: { width: wordsWidth, height: free } }), [words, room.width, height, wordsWidth, free]);
  const marks = useMemo(() => marksOf(plan.roads, (id) => weightOf(words.roads.get(id)!)), [plan, words]);
  // The ring is a picture, so a screen reader hears of it what is told at the pointer.
  const noteOf = ({ id, kind }: Spot): string | undefined => (kind === "client" || words.places.get(id)!.isUnsure ? undefined
    : ringWords(snapshot.glance.hours.find((one) => one.place === id), snapshot.glance.unread.some(({ place }) => place === id), speech.t));
  const parts: PartProps = { plan, marks, words, opened, onOpen, onPoint: setPointed };
  return (
    <section className="town" ref={host} data-fits={plan.fits} data-tone={snapshot.headline.tone} aria-label={speech.t("home.map")}>
      <Picture plan={plan} marks={marks} words={words} snapshot={snapshot} />
      <div className="town-words" ref={lead} style={{ maxWidth: wordsWidth }}>{children}</div>
      {plan.fields.map(({ id, name, left, top, wing }) => {
        const target = { kind: "group", id } as const;
        const hasTodo = hasOpen(snapshot.findings, snapshot.states.find((one) => one.target === id)?.findingIds);
        return <button key={id} type="button" className="town-field-name" data-focus={`group ${id}`} aria-expanded={isSame(opened, target)} aria-label={hasTodo ? `${name}, ${speech.t("ui.todo")}` : name} style={{ left: wing?.left ?? left, top }} onClick={() => onOpen(target)}>{name}{hasTodo && <i className="todo-dot" />}</button>;
      })}
      <RoadButtons {...parts} />
      <Tags {...parts} />
      {plan.spots.map((spot) => <PlaceButton key={spot.id} spot={spot} note={noteOf(spot)} {...parts} />)}
      {words.isAsking && <p className="town-foot"><span aria-hidden="true">?</span> {speech.t("home.guide_unknown")}</p>}
      <Told target={pointed} plan={plan} words={words} snapshot={snapshot} width={room.width} />
    </section>
  );
}

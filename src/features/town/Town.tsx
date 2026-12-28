// The map: every place stands in the ring of its last hour, and roads lead from one to the next.
// The words of the screen stand on the same ground at the top left, and the map goes round them.

import { type KeyboardEvent, type ReactNode, useId, useMemo, useRef, useState } from "react";
import type { CountedHour, HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { useSize } from "../../hooks/useSize.ts";
import { type Speech, useSpeech } from "../../i18n/texts.ts";
import type { Point } from "../flow/geometry.ts";
import { hasOpen, placeWords } from "../flow/places.ts";
import { roadWords } from "../flow/roads.ts";
import { isSame, type Opened } from "../sheet/opened.ts";
import { StateMark } from "../state/StateMark.tsx";
import { type Arrival, useArrival } from "./arrival.ts";
import { type TownWords, townWords, weightOf } from "./content.ts";
import type { PartProps, Target } from "./parts.ts";
import { edgesOf, FLAT, ground, middleOf, PLAZA, ROAD, TALL } from "./path.ts";
import { Picture } from "./Picture.tsx";
import { marksOf } from "./route.ts";
import { planOf, type Spot, type TownPlan, wordsRoom } from "./plan.ts";
import { shownHour } from "./ring.ts";
import { Tags } from "./Tags.tsx";
import "./town.css";
import "./arrival.css";

const FIRST_ROOM = { width: 1280, height: 688 };
/** Half the most width of what is told at the pointer, and the room it needs above */
const [TOLD, TOLD_TALL] = [184, 96];
/** Height of the line that says what "?" means */
const FOOT = 30;

interface TownProps {
  snapshot: HomeSnapshot;
  opened: Opened | null;
  onOpen: (target: Opened) => void;
  /** Plays once: the map comes out of the small ring. It simply stands where nothing is given, or where no place has a ring. */
  arrival?: Arrival | null;
  /** Headline and rows. They stand at the top left of the map. */
  children: ReactNode;
}

const lineOf = (line: readonly Point[]): string => line.map(([x, y], i) => `${i === 0 ? "M" : "L"}${x} ${y}`).join("");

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

export function Town({ snapshot, opened, onOpen, arrival = null, children }: TownProps) {
  const speech = useSpeech();
  const host = useRef<HTMLElement>(null);
  const lead = useRef<HTMLDivElement>(null);
  const room = useSize(host, FIRST_ROOM);
  const { height: free } = useSize(lead, { width: 0, height: 0 });
  const hasLead = snapshot.nodes.some(({ id, presence }) => id === snapshot.glance.ring && presence === "present");
  const stage = useArrival(hasLead ? arrival : null);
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
    <section className="town" ref={host} data-fits={plan.fits} data-tone={snapshot.headline.tone} data-arriving={stage ?? undefined} data-first={stage ? arrival?.isFirst : undefined} aria-label={speech.t("home.map")}>
      <Picture plan={plan} marks={marks} words={words} snapshot={snapshot} from={stage && arrival ? arrival.ring : null} />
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

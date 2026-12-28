// The labels of what is unusual, and where each of them stands.

import type { CSSProperties } from "react";
import { inkWidth } from "../flow/geometry.ts";
import type { PartProps } from "./parts.ts";
import { FLAT, isUpright, middleOf, type Piece, ROAD, TALL } from "./path.ts";
import { type Field, NAME_SIZE, type Spot, type TownPlan } from "./plan.ts";
import type { Mark } from "./route.ts";

/** Least height of what can be pressed */
const TARGET = 44;

/** Height of one line of a label, and the air beside a road */
const [LINE, AIR] = [24, 8];

type Side = "above" | "above-left" | "above-right" | "left" | "right";
interface Place { side: Side; style: CSSProperties }
/** What leaves a place of the rows is written above its thing, beside the street and not over it. */
function aboveThing([[plate, y], [street]]: Piece, i: number, count: number, R: number, field: Field | undefined, start: Spot): Place {
  const low = y - TALL * R + 4;
  // Where the window ends above, the lines move together. Every label keeps a line of its own to press.
  const step = Math.max(LINE, Math.min(TARGET, (low - TARGET) / Math.max(1, count - 1)));
  const top = low - i * step;
  if (street > plate) return { side: "above-left", style: { left: street - AIR, top } };
  // In a low window the highest row has no room above it. Then they stand at the other side of the thing, where nothing is.
  if (low - (count - 1) * step < LINE) return { side: "above-right", style: { left: start.x + TALL * R, top: y - (ROAD * R) / 2 - i * LINE } };
  const isUnderName = field !== undefined && low - (count - 1) * step - TARGET < field.top + TARGET;
  return { side: "above-right", style: { left: Math.max(street + AIR, isUnderName ? field.left + inkWidth(field.name, NAME_SIZE) + 2 * AIR + 14 : 0), top } };
}

interface Labelled { mark: Mark; road: TownPlan["roads"][number]; start: Spot; end: Spot; /** Which of the labels on this piece */ i: number; count: number; R: number; /** Ground of the place that sends */ field: Field | undefined }
/** Where the label of a road stands */
function tagAt({ mark: { piece }, road: { line, isFar }, start, end, i, count, R, field }: Labelled): Place {
  const [x, y] = middleOf(piece);
  if (!isUpright(piece)) {
    if (isFar) return aboveThing(piece, i, count, R, field, start);
    // Between two plates a label breaks into lines rather than cover them.
    return { side: "above", style: { left: x, top: y - (ROAD * R * FLAT) / 2 - 4, maxWidth: Math.max(64, Math.abs(piece[1][0] - piece[0][0]) + 0.5 * R) } };
  }
  const away = (ROAD * R) / 2 + AIR;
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
export function Tags({ plan: { R, roads, spots, fields }, marks, words, onOpen, onPoint }: PartProps) {
  return marks.flatMap((mark) => mark.ids.filter((id) => words.roads.get(id)!.tag !== null).map((id, i, { length: count }) => {
    const { tag, paint } = words.roads.get(id)!;
    const road = roads.find((one) => one.id === id)!;
    const spotOf = (place: string): Spot => spots.find((one) => one.id === place)!;
    const [start, end] = [spotOf(road.from), spotOf(road.to)];
    const target = { kind: "road", id } as const;
    const { side, style } = tagAt({ mark, road, start, end, i, count, R, field: fields.find((one) => one.id === start.groupId) });
    // The road itself is the button for keyboard and screen reader.
    return <button key={id} type="button" tabIndex={-1} aria-hidden="true" className="town-tag" data-road={id} data-paint={paint} data-side={side} style={style}
      onMouseDown={(event) => event.preventDefault()} onClick={() => onOpen(target)} onMouseEnter={() => onPoint(target)} onMouseLeave={() => onPoint(null)}>{road.isFar && start.kind !== "client" ? `${end.name}: ${tag}` : tag}</button>;
  }));
}

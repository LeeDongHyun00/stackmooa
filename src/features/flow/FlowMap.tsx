import { memo, type KeyboardEvent, useCallback, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import type { Size } from "../../hooks/useSize.ts";
import { useTheme } from "../../hooks/useTheme.ts";
import { useSpeech } from "../../i18n/texts.ts";
import { isSame, type Opened } from "../sheet/opened.ts";
import { StateMark } from "../state/StateMark.tsx";
import { useBeads } from "./beads.ts";
import { clayOf, PHOTO } from "./clay.ts";
import { fontsFor, mapContent, mapSize } from "./content.ts";
import { FLAT, layout, type MapLayout, type PlacedPlace, UP } from "./layout.ts";
import { pathOf } from "./geometry.ts";
import { hasOpen, type PlaceContent, placesOf, placeWords } from "./places.ts";
import { isBlind, roadsOf, roadWords } from "./roads.ts";
import { Beads, type Laid, RoadLabels, RoadPicture } from "./Roads.tsx";
import "./flow.css";

const NAME_HEIGHT = 28;

interface FlowMapProps {
  snapshot: HomeSnapshot;
  opened: Opened | null;
  onOpen: (target: Opened) => void;
  /** The dots on the roads stand still. */
  isStill: boolean;
  /** What the stage gives it */
  room: Size;
  /** Width of the whole home screen. Letters follow it, so that opening a place makes nothing smaller. */
  homeWidth: number;
}

type Spot = { kind: "place" | "road"; id: string } | null;

const Clay = memo(function Clay({ src, left, top, width, height }: { src: string; left: number; top: number; width: number; height: number }) {
  return <img className="clay" alt="" draggable={false} src={src} style={{ left, top, width, height }} />;
});

/** A place that may not exist: an empty plate with a question mark */
function Ghost({ place: { x, y }, r }: { place: PlacedPlace; r: number }) {
  return (
    <svg className="clay-ghost" viewBox="-60 -60 120 90" aria-hidden="true" style={{ left: x - 60, top: y - 60, width: 120, height: 90 }}>
      <ellipse rx={r - 1} ry={(r - 1) * FLAT} /><path d="M-10 -27a10 10 0 1 1 15 8.7c-3.8 2.3-5 4-5 7.8M0 -.5v.1" />
    </svg>
  );
}

function Things({ map: { places, u, r }, contents }: { map: MapLayout; contents: Map<string, PlaceContent> }) {
  const theme = useTheme();
  const [width, height] = [PHOTO.width * u, PHOTO.height * u];
  return places.toSorted((a, b) => a.y - b.y).map((place) => {
    const { isUnsure, kind, clay } = contents.get(place.id)!;
    if (isUnsure) return <Ghost key={place.id} place={place} r={r} />;
    return <Clay key={place.id} src={clayOf(kind, clay, theme)} left={place.x - width / 2 + PHOTO.x * u} top={place.y - height / 2 - PHOTO.y * u} width={width} height={height} />;
  });
}

interface SpotProps { onSpot: (spot: Spot) => void }

function PlaceButton({ place, map: { u, r, fonts }, content, isOpen, onOpen, onSpot }: { place: PlacedPlace; map: MapLayout; content: PlaceContent; isOpen: boolean; onOpen: FlowMapProps["onOpen"] } & SpotProps) {
  const speech = useSpeech();
  const target = { kind: "place", id: place.id } as const;
  const up = (UP - 0.08) * u;
  const foot = r * FLAT + 4;
  const isTold = content.tone === "critical" || content.tone === "warning";
  return (
    <button type="button" className="flow-place" data-focus={`place ${place.id}`} data-unsure={content.isUnsure} aria-expanded={isOpen} aria-label={placeWords(content, speech)}
      style={{ left: place.x - r - 8, top: place.y - up, width: 2 * r + 16, height: up + foot + NAME_HEIGHT }}
      onClick={() => onOpen(target)} onMouseEnter={() => onSpot(target)} onMouseLeave={() => onSpot(null)} onFocus={() => onSpot(target)} onBlur={() => onSpot(null)}>
      <span className="flow-name" data-told={isTold} style={{ top: up + foot + 3, maxWidth: place.nameWidth, fontSize: fonts.name }}>
        {content.mark && <StateMark mark={content.mark} tone={content.tone} size={16} />}
        {content.hasTodo && <i className="todo-dot" />}
        <span>{place.name}</span>
      </span>
    </button>
  );
}

function RoadButtons({ map: { width, height, roadWidth }, roads, opened, onOpen, onSpot }: { map: MapLayout; roads: Laid[]; opened: Opened | null; onOpen: FlowMapProps["onOpen"] } & SpotProps) {
  const speech = useSpeech();
  return (
    <svg className="flow-roads" viewBox={`0 0 ${width} ${height}`} width={width} height={height}>
      {roads.map(({ id, points, content }) => {
        const target = { kind: "road", id } as const;
        const press = (event: KeyboardEvent): void => {
          if (event.key !== "Enter" && event.key !== " ") return;
          event.preventDefault();
          onOpen(target);
        };
        // A button cannot have the shape of a road, so the path is one.
        // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role
        return <path key={id} role="button" tabIndex={0} data-focus={`road ${id}`} aria-expanded={isSame(opened, target)} aria-label={roadWords(content, speech)} d={pathOf(points)} strokeWidth={roadWidth + 6}
          onClick={() => onOpen(target)} onKeyDown={press} onFocus={() => onSpot(target)} onBlur={() => onSpot(null)} />;
      })}
    </svg>
  );
}

/** Where the frame scrolls, what is open comes into view. */
function useInView(host: { current: HTMLElement | null }, place: PlacedPlace | undefined, map: MapLayout): void {
  const id = place?.id;
  useLayoutEffect(() => {
    const frame = host.current;
    if (frame && place) frame.scrollTo({ left: place.x - frame.clientWidth / 2, top: place.y - frame.clientHeight / 2 });
    // Only when another place opens or the map takes another size, never for new numbers.
    // oxlint-disable-next-line react/exhaustive-deps
  }, [id, map.width, map.height]);
}

/** The map: every place, every road, and what travels on them. */
export function FlowMap({ snapshot, opened, onOpen, isStill, room, homeWidth }: FlowMapProps) {
  const speech = useSpeech();
  const host = useRef<HTMLElement>(null);
  const [spot, setSpot] = useState<Spot>(null);
  const contents = useMemo(() => new Map(placesOf(snapshot, isBlind(snapshot), speech).map((one) => [one.id, one])), [snapshot, speech]);
  const roadContents = useMemo(() => roadsOf(snapshot, speech), [snapshot, speech]);
  const map = useMemo(() => {
    const { width, height } = mapSize(contents.size, room.width, room.height);
    return layout(mapContent(snapshot, roadContents, speech), width, height, fontsFor(homeWidth, width));
  }, [snapshot, roadContents, speech, contents.size, room, homeWidth]);
  const roads = useMemo(() => map.roads.map((road): Laid => ({ ...road, content: roadContents.find((one) => one.id === road.id)! })), [map, roadContents]);
  useBeads(host, isStill);
  const openPlace = opened?.kind === "place" ? map.places.find((one) => one.id === opened.id) : undefined;
  useInView(host, openPlace, map);
  const isFar = useCallback((id: string): boolean => {
    if (!spot) return false;
    const road = roads.find((one) => one.id === id);
    return spot.kind === "road" ? spot.id !== id : road?.from !== spot.id && road?.to !== spot.id;
  }, [spot, roads]);

  return (
    <section className="flow" ref={host} aria-label={speech.t("home.map")}>
      <div className="flow-map" data-trouble={roads.some((one) => one.content.isLoud)} style={{ width: map.width, height: map.height }}>
        <RoadPicture map={map} roads={roads} isFar={isFar} />
        <div className="flow-things"><Things map={map} contents={contents} /></div>
        {!isStill && <Beads roads={roads} isFar={isFar} />}
        <RoadLabels map={map} roads={roads} isFar={isFar} />
        {map.places.map((place) => <PlaceButton key={place.id} place={place} map={map} content={contents.get(place.id)!} isOpen={isSame(opened, { kind: "place", id: place.id })} onOpen={onOpen} onSpot={setSpot} />)}
        {map.groups.map(({ id, name, left, top }) => {
          const target = { kind: "group", id } as const;
          const hasTodo = hasOpen(snapshot.findings, snapshot.states.find((one) => one.target === id)?.findingIds);
          return <button key={id} type="button" className="flow-group" data-focus={`group ${id}`} aria-expanded={isSame(opened, target)} aria-label={hasTodo ? `${name}, ${speech.t("ui.todo")}` : name} style={{ left: left + 10, top: top + 4, fontSize: map.fonts.amount }} onClick={() => onOpen(target)}>{name}{hasTodo && <i className="todo-dot" />}</button>;
        })}
        <RoadButtons map={map} roads={roads} opened={opened} onOpen={onOpen} onSpot={setSpot} />
      </div>
    </section>
  );
}

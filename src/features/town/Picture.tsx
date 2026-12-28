// The picture itself: ground, arrows, rings and things. What can be pressed lies over it as buttons.

import { type CSSProperties, useMemo } from "react";
import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { useTheme } from "../../hooks/useTheme.ts";
import { flightOf, type RingAt } from "./arrival.ts";
import type { TownWords } from "./content.ts";
import { Ground } from "./Ground.tsx";
import type { TownPlan } from "./plan.ts";
import { Ring } from "./Ring.tsx";
import type { Mark } from "./route.ts";
import { photoAt, thingOf } from "./things.ts";
import { Trip } from "./Trip.tsx";
import { useNews } from "./useNews.ts";
import { useRisen } from "./useRisen.ts";

interface PictureProps { plan: TownPlan; marks: Mark[]; words: TownWords; snapshot: HomeSnapshot; /** The ring that lies down now and becomes that of `lead` */ from: RingAt | null }

export function Picture({ plan, marks, words, snapshot, from }: PictureProps) {
  const theme = useTheme();
  const { hours, unread, ring: lead } = snapshot.glance;
  const news = useNews(hours);
  const risen = useRisen(words.places, from !== null);
  const { R, spots, roads, shared } = plan;
  const ends = roads.flatMap((one) => ({ ...one, content: words.roads.get(one.id)! }));
  const users = spots.find(({ kind }) => kind === "client")?.id;
  const sharing = ends.filter(({ from, isOnStreet }) => from === users && isOnStreet);
  const isMoving = ends.some(({ content }) => content.isCounted) && sharing.some(({ content }) => content.arrows !== null && content.arrows !== "unknown");
  // The site and the database have no hour. What comes from there is as new as its other end, or as another place of the same provider.
  const groupOf = (id: string): string | null | undefined => spots.find((one) => one.id === id)?.groupId;
  const isFresh = (from: string, to: string): boolean => news.has(to) || (!hours.some(({ place }) => place === to) && (news.has(from) || spots.some(({ id, groupId }) => groupId === groupOf(to) && news.has(id))));
  const runs = ({ from, to, content }: (typeof ends)[number]): boolean => content.isCounted && isFresh(from, to);
  const isNew = ({ from, to }: (typeof ends)[number]): boolean => risen.has(from) || risen.has(to);
  const isStreetRunning = sharing.some(runs);
  const painted = useMemo(() => new Set(marks.map(({ id }) => id)), [marks]);
  // Running arrows are drawn anew, so that every new minute lets them run once.
  const keyOf = (id: string, isRunning: boolean): string => (isRunning ? `${id} ${snapshot.asOf}` : id);
  return (
    <svg className="town-picture" aria-hidden="true">
      <Ground plan={plan} painted={painted} places={words.places} roads={words.roads} risen={risen} />
      {shared && isMoving && <Trip key={keyOf("street", isStreetRunning)} road={null} kind="ok" piece={shared} R={R} paint={null} isRunning={isStreetRunning} isNew={sharing.every(isNew)} />}
      {marks.map(({ id, piece }) => {
        const one = ends.find((end) => end.id === id)!;
        const { arrows, paint } = one.content;
        return arrows && <Trip key={keyOf(id, runs(one))} road={id} kind={arrows} piece={piece} R={R} paint={paint} isRunning={runs(one)} isNew={isNew(one)} />;
      })}
      {spots.filter(({ id, kind }) => kind !== "client" && !words.places.get(id)!.isUnsure).map((spot) => {
        const { id, x, y } = spot;
        const hour = hours.find((one) => one.place === id);
        const ring = { x, y, hour, plate: words.places.get(id)!.plate, isUnread: unread.some((one) => one.place === id) };
        const isLead = from !== null && id === lead;
        return (
          <g key={id} className="town-lying" data-lead={isLead} data-risen={risen.has(id)} style={{ ...(from && flightOf(from, spot, R)), "--turn": risen.get(id) ?? 0 } as CSSProperties}>
            {/* The small ring has thicker ticks for its size. So it comes as it was, and turns into that of the map on its way. */}
            {isLead && <g className="town-ring-before" transform={`translate(${x} ${y}) scale(${R / from.R}) translate(${-x} ${-y})`}><Ring {...ring} R={from.R} readBefore={undefined} /></g>}
            <g className="town-ring-now"><Ring {...ring} R={R} readBefore={news.get(id)} /></g>
          </g>
        );
      })}
      {spots.toSorted((a, b) => a.y - b.y).map(({ id, kind, x, y }) => {
        const { clay, isUnsure } = words.places.get(id)!;
        const turn = risen.get(id);
        const style = { transformOrigin: `${x}px ${y}px`, "--turn": turn ?? (from ? spots.findIndex((one) => one.id === id) / spots.length : 0) } as CSSProperties;
        return <image key={id} className="town-thing" data-unsure={isUnsure} data-risen={turn !== undefined} style={style} href={thingOf(kind, clay, theme)} {...photoAt(x, y, R)} />;
      })}
    </svg>
  );
}

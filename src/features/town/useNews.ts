import { useState } from "react";
import type { CountedHour } from "../../../docs/stage1/contracts/screen.ts";

type ReadTo = ReadonlyMap<string, number>;
const readToOf = (hours: readonly CountedHour[]): ReadTo => new Map(hours.map(({ place, readTo }) => [place, Date.parse(readTo)]));

/** Since the picture before this one: up to when each place had been read, for those that were read further. Empty for the first picture. */
export function useNews(hours: readonly CountedHour[]): ReadTo {
  const [seen, setSeen] = useState<{ hours: readonly CountedHour[]; news: ReadTo }>({ hours, news: new Map() });
  if (seen.hours === hours) return seen.news;
  const [before, now] = [readToOf(seen.hours), readToOf(hours)];
  const news = new Map([...before].filter(([place, time]) => (now.get(place) ?? time) > time));
  setSeen({ hours, news });
  return news;
}

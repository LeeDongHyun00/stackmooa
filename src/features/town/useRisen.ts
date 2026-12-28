import { useState } from "react";
import type { TownPlaceContent } from "./content.ts";

type Places = ReadonlyMap<string, TownPlaceContent>;
const NONE: ReadonlyMap<string, number> = new Map();

/** Places that were only a guess in the picture before this one, each with its turn from 0 to below 1. They rise out of the dots. */
export function useRisen(places: Places): ReadonlyMap<string, number> {
  const [seen, setSeen] = useState<{ places: Places; risen: ReadonlyMap<string, number> }>({ places, risen: NONE });
  if (seen.places === places) return seen.risen;
  // A place that was drawn before its service was read had no id of its own yet, so what comes in its stead has the same kind.
  const replaced = new Set([...seen.places.values()].filter(({ id, isUnsure }) => isUnsure && !places.has(id)).map(({ kind }) => kind));
  const wasGuess = ({ id, kind }: TownPlaceContent): boolean => seen.places.get(id)?.isUnsure ?? replaced.has(kind);
  const ids = [...places.values()].filter((one) => !one.isUnsure && wasGuess(one)).map(({ id }) => id);
  const risen = ids.length === 0 ? NONE : new Map(ids.map((id, i) => [id, i / ids.length]));
  setSeen({ places, risen });
  return risen;
}

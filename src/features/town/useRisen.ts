import { useState } from "react";
import type { TownPlaceContent } from "./content.ts";

type Places = ReadonlyMap<string, TownPlaceContent>;
const NONE: ReadonlyMap<string, number> = new Map();

/** Places that were only a guess in the picture before this one, each with its turn from 0 to below 1. They rise out of the dots. */
export function useRisen(places: Places): ReadonlyMap<string, number> {
  const [seen, setSeen] = useState<{ places: Places; risen: ReadonlyMap<string, number> }>({ places, risen: NONE });
  if (seen.places === places) return seen.risen;
  // By kind: a place that was drawn before its service was read had no id yet.
  const guessed = new Set([...seen.places.values()].filter(({ isUnsure }) => isUnsure).map(({ kind }) => kind));
  const ids = [...places.values()].filter(({ kind, isUnsure }) => !isUnsure && guessed.has(kind)).map(({ id }) => id);
  const risen = ids.length === 0 ? NONE : new Map(ids.map((id, i) => [id, i / ids.length]));
  setSeen({ places, risen });
  return risen;
}

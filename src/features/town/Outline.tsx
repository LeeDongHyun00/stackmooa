// The map while a service is being connected. Nothing in it can be opened yet, so it is one picture with a list of its places for a screen reader.

import { useMemo, useRef } from "react";
import type { Provider } from "../../../docs/stage1/contracts/ingest.ts";
import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { useSize } from "../../hooks/useSize.ts";
import { useSpeech, withNames } from "../../i18n/texts.ts";
import { placeWords } from "../flow/places.ts";
import { townWords, weightOf } from "./content.ts";
import { outlineOf } from "./outline.ts";
import { PlaceName } from "./PlaceName.tsx";
import { Picture } from "./Picture.tsx";
import { planOf } from "./plan.ts";
import { marksOf } from "./route.ts";
import "./town.css";
import "./arrival.css";

const FIRST_ROOM = { width: 720, height: 600 };
const NO_WORDS = { width: 0, height: 0 };

interface OutlineProps {
  /** Which providers the map is for */
  providers: readonly Provider[];
  /** What was read so far. What it holds is real, and rises out of the dots when it comes. */
  known: HomeSnapshot | null;
}

export function Outline({ providers, known }: OutlineProps) {
  const speech = useSpeech();
  const host = useRef<HTMLElement>(null);
  const room = useSize(host, FIRST_ROOM);
  const home = useMemo(() => outlineOf(providers, known), [providers, known]);
  const words = useMemo(() => {
    const said = townWords(home, withNames(speech, [...home.groups, ...home.nodes]));
    // The users are there, also while nothing about the service is known.
    return { ...said, places: new Map([...said.places].map(([id, one]) => [id, one.kind === "client" ? { ...one, clay: "ok", plate: "plain" } as const : one])) };
  }, [home, speech]);
  const plan = useMemo(() => planOf(words.plan, { ...room, words: NO_WORDS }), [words, room]);
  const marks = useMemo(() => marksOf(plan.roads, (id) => weightOf(words.roads.get(id)!)), [plan, words]);
  return (
    <section className="town" ref={host} data-fits={plan.fits} data-tone={home.headline.tone} aria-label={speech.t("home.map")}>
      <Picture plan={plan} marks={marks} words={words} snapshot={home} from={null} />
      {plan.fields.map(({ id, name, left, top, wing }) => <p key={id} className="town-field-name" style={{ left: wing?.left ?? left, top }}>{name}</p>)}
      <ul className="town-list">
        {plan.spots.map(({ id, x, y, name, nameWidth, nameHeight }) => {
          const content = words.places.get(id)!;
          // A guess is told by its dots. Six signs that nothing is known would only be noise.
          return (
            <li key={id} className="town-place" data-unsure={content.isUnsure} style={{ left: x, top: y + 0.56 * plan.R }}>
              <span className="town-ears">{placeWords(content, speech)}</span>
              <span aria-hidden="true"><PlaceName content={content.isUnsure ? { ...content, mark: null } : content} name={name} style={{ width: nameWidth, height: nameHeight }} /></span>
            </li>
          );
        })}
      </ul>
    </section>
  );
}

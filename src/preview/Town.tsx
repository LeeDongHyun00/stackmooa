// The new map beside today's screen, until the window is switched over to it. Opened as /town.html?demo=normal&step=1&locale=en&theme=dark.
// `case` changes the picture into one that no demo has (features/town/cases.ts).
// `ring=120,560,34` (middle and radius in the map) lets the map come out of a small ring, `first` as the first time ever, `wait` before the window is seen.
// `outline` shows the map that is still dotted while a service is being connected.
// `next` in the address or the button at the foot goes to the following step, as a new picture from Rust would.

import { StrictMode, useMemo, useState } from "react";
import { createRoot } from "react-dom/client";
import { CASES } from "../features/town/cases.ts";
import type { Arrival } from "../features/town/arrival.ts";
import { Outline } from "../features/town/Outline.tsx";
import { Town } from "../features/town/Town.tsx";
import type { Opened } from "../features/sheet/opened.ts";
import { useLook } from "../hooks/useLook.ts";
import type { HomeSnapshot } from "../../docs/stage1/contracts/screen.ts";
import { SpeechContext, speechFor, withNames } from "../i18n/texts.ts";
import { homeOf, stepOf } from "../test/home.ts";
import { readView, stepCount } from "./view.ts";
import "virtual:tokens.css";
import "../styles/base.css";
import "../styles/components.css";
import "./town.css";

/** The ring in the address, or null */
function ringOf(query: URLSearchParams): Arrival["ring"] | null {
  const [x, y, R] = (query.get("ring") ?? "").split(",").map(Number);
  return x && y && R ? { x, y, R } : null;
}

/** What is known after the first key: only what belongs to one provider */
function partOf(home: HomeSnapshot, provider: string): HomeSnapshot {
  const groups = home.groups.filter((one) => one.provider === provider);
  const nodes = home.nodes.filter(({ groupId }) => groupId === null || groups.some(({ id }) => id === groupId));
  const isIn = (id: string): boolean => nodes.some((one) => one.id === id);
  return { ...home, groups, nodes, edges: home.edges.filter(({ from, to }) => isIn(from) && isIn(to)) };
}

const PROVIDERS = ["vercel", "supabase"] as const;
/** Nothing, one key, both keys */
export function OutlinePreview({ search }: { search: string }) {
  const view = useMemo(() => readView(search), [search]);
  const [keys, setKeys] = useState(view.step - 1);
  useLook(view);
  const home = useMemo(() => homeOf(stepOf(view.demo, 0)), [view.demo]);
  const known = useMemo(() => (keys === 0 ? null : keys === 1 ? partOf(home, "vercel") : home), [home, keys]);
  const speech = useMemo(() => speechFor(view.locale), [view.locale]);
  return (
    <SpeechContext value={speech}>
      <main className="town-preview">
        <Outline providers={PROVIDERS} known={known} />
        <footer><button type="button" id="next" onClick={() => setKeys((keys + 1) % 3)}>{keys} / 2 →</button></footer>
      </main>
    </SpeechContext>
  );
}

/** The headline and up to five rows, in place of the words that come with their own piece */
const ROWS = 5;

export function TownPreview({ search }: { search: string }) {
  const view = useMemo(() => readView(search), [search]);
  const [step, setStep] = useState(view.step);
  const query = useMemo(() => new URLSearchParams(search), [search]);
  const [arrival, setArrival] = useState<Arrival | null>(() => { const ring = ringOf(query); return ring && { ring, isFirst: query.has("first"), isWaiting: query.has("wait") }; });
  const [opened, setOpened] = useState<Opened | null>(null);
  useLook(view);
  const snapshot = useMemo(() => (CASES[query.get("case") ?? ""] ?? ((home) => home))(homeOf(stepOf(view.demo, step - 1))), [view.demo, step, query]);
  const speech = useMemo(() => withNames(speechFor(view.locale), [...snapshot.groups, ...snapshot.nodes]), [view.locale, snapshot]);
  const rows = snapshot.states.filter(({ target }) => snapshot.nodes.some(({ id, presence, kind }) => id === target && presence === "present" && kind !== "client")).slice(0, ROWS);
  return (
    <SpeechContext value={speech}>
      <main className="town-preview">
        <Town snapshot={snapshot} opened={opened} onOpen={setOpened} arrival={arrival}>
          <div className="town-preview-words">
            <h1>{speech.say(snapshot.headline.message)}</h1>
            <dl>{rows.map(({ target, summary }) => <div key={target}><dt>{speech.nameOf(target)}</dt><dd>{speech.say(summary)}</dd></div>)}</dl>
          </div>
        </Town>
        <footer>
          <button type="button" id="next" disabled={step >= stepCount(view.demo)} onClick={() => setStep(step + 1)}>{step} / {stepCount(view.demo)} →</button>
          {arrival && <button type="button" id="again" onClick={() => setArrival({ ...arrival, isWaiting: false })}>↺</button>}
          <span>{opened && "id" in opened ? `${opened.kind}: ${speech.nameOf(opened.id)}` : null}</span>
        </footer>
      </main>
    </SpeechContext>
  );
}

const root = document.getElementById("town");
if (root) createRoot(root).render(<StrictMode>{new URLSearchParams(location.search).has("outline") ? <OutlinePreview search={location.search} /> : <TownPreview search={location.search} />}</StrictMode>);

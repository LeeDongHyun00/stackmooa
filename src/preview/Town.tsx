// The new map beside today's screen, until the window is switched over to it. Opened as /town.html?demo=normal&step=1&locale=en&theme=dark.
// `case` changes the picture into one that no demo has (features/town/cases.ts).
// `next` in the address or the button at the foot goes to the following step, as a new picture from Rust would.

import { StrictMode, useMemo, useState } from "react";
import { createRoot } from "react-dom/client";
import { CASES } from "../features/town/cases.ts";
import { Town } from "../features/town/Town.tsx";
import type { Opened } from "../features/sheet/opened.ts";
import { useLook } from "../hooks/useLook.ts";
import { SpeechContext, speechFor, withNames } from "../i18n/texts.ts";
import { homeOf, stepOf } from "../test/home.ts";
import { readView, stepCount } from "./view.ts";
import "virtual:tokens.css";
import "../styles/base.css";
import "../styles/components.css";
import "./town.css";

/** The headline and up to five rows, in place of the words that come with their own piece */
const ROWS = 5;

export function TownPreview({ search }: { search: string }) {
  const view = useMemo(() => readView(search), [search]);
  const [step, setStep] = useState(view.step);
  const [opened, setOpened] = useState<Opened | null>(null);
  useLook(view);
  const snapshot = useMemo(() => (CASES[new URLSearchParams(search).get("case") ?? ""] ?? ((home) => home))(homeOf(stepOf(view.demo, step - 1))), [view.demo, step, search]);
  const speech = useMemo(() => withNames(speechFor(view.locale), [...snapshot.groups, ...snapshot.nodes]), [view.locale, snapshot]);
  const rows = snapshot.states.filter(({ target }) => snapshot.nodes.some(({ id, presence, kind }) => id === target && presence === "present" && kind !== "client")).slice(0, ROWS);
  return (
    <SpeechContext value={speech}>
      <main className="town-preview">
        <Town snapshot={snapshot} opened={opened} onOpen={setOpened}>
          <div className="town-preview-words">
            <h1>{speech.say(snapshot.headline.message)}</h1>
            <dl>{rows.map(({ target, summary }) => <div key={target}><dt>{speech.nameOf(target)}</dt><dd>{speech.say(summary)}</dd></div>)}</dl>
          </div>
        </Town>
        <footer>
          <button type="button" id="next" disabled={step >= stepCount(view.demo)} onClick={() => setStep(step + 1)}>{step} / {stepCount(view.demo)} →</button>
          <span>{opened && "id" in opened ? `${opened.kind}: ${speech.nameOf(opened.id)}` : null}</span>
        </footer>
      </main>
    </SpeechContext>
  );
}

const root = document.getElementById("town");
if (root) createRoot(root).render(<StrictMode><TownPreview search={location.search} /></StrictMode>);

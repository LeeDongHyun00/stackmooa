import { useEffect, useRef, useState } from "react";
import type { HomeSnapshot } from "../../docs/stage1/contracts/screen.ts";
import { meaningOf } from "../features/lead/answer.ts";
import { sortFindings } from "../features/lead/findings.ts";
import { useSpeech } from "../i18n/texts.ts";

/** Reads out another headline, or a further problem, once. New numbers alone say nothing. */
export function Announcer({ snapshot }: { snapshot: HomeSnapshot }) {
  const { say } = useSpeech();
  const meaning = meaningOf(snapshot);
  const before = useRef(meaning);
  const [words, setWords] = useState("");
  useEffect(() => {
    if (before.current === meaning) return;
    before.current = meaning;
    const { lead, open } = sortFindings(snapshot);
    setWords([snapshot.headline.message, ...open.filter((one) => one !== lead).map((one) => one.title)].map(say).join(". "));
  }, [meaning, snapshot, say]);
  return <p className="for-ears" aria-live="polite" aria-atomic="true">{words}</p>;
}

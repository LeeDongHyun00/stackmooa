// The text in the preview of the browser. In the app Rust writes it.

import type { Evidence } from "../../../docs/stage1/contracts/screen.ts";
import { type Speech, speechFor, withNames } from "../../i18n/texts.ts";
import type { PreviewAnswers } from "../../preview/rust.ts";
import { findingOf } from "../lead/preview.ts";

function lineOf({ label, value, windowSec, compare }: Evidence, { t, say, show }: Speech): string {
  const over = (seconds: number | null): string => (seconds === null ? "" : ` (${t("card.over", { duration: { type: "duration", value: seconds } })})`);
  const before = compare ? `, ${say(compare.label)} ${show(compare.value)}${over(compare.windowSec)}` : "";
  return `- ${say(label)}: ${show(value)}${over(windowSec)}${before}`;
}

export const answers: PreviewAnswers = (step) => ({
  ai_preview: ({ question, logSampleIds: _none, ...ref }) => {
    const { title, impact, evidence, question: asked } = findingOf(step, ref);
    const { groups, nodes } = step.expected;
    const speech = withNames(speechFor(document.documentElement.lang === "en" ? "en" : "ko"), [...groups, ...nodes]);
    const subjects = asked?.subjects.map((one) => `- ${one.label}`) ?? [];
    const parts = [
      `${speech.say(title)}\n${speech.say(impact)}`,
      [`${speech.t("ui.evidence")}:`, ...evidence.map((one) => lineOf(one, speech))].join("\n"),
      subjects.join("\n"),
      question ?? "",
    ];
    return { previewId: "preview", text: parts.filter(Boolean).join("\n\n"), masked: [] };
  },
});

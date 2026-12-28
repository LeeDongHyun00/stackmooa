import { useSpeech } from "../../i18n/texts.ts";
import { Rows } from "../words/Rows.tsx";
import type { AiText } from "./useAiText.ts";

/** The text for an AI, shown before anything happens to it. Copying stands in the bar. */
export function AiPage({ ai: { preview, error, retry, text } }: { ai: AiText }) {
  const { t, say, show } = useSpeech();
  return (
    <div className="nw-page nw-two" data-page="ai">
      <section>
        <h1 tabIndex={-1} id="nw-ai">{t("page.ai")}</h1>
        <p className="nw-lead">{t("ui.ai_note")}</p>
        {preview && <><h2>{t("page.masked")}</h2>{preview.masked.length > 0 ? <Rows rows={preview.masked.map(({ kind, count }) => ({ name: t(`mask.${kind}`), text: show({ type: "count", value: count }) }))} /> : <p>{t("page.nothing_masked")}</p>}</>}
        <p className="nw-soft">{t("preview.names")}</p>
      </section>
      <section>
        {/* A long text scrolls, so the keyboard must be able to reach it. */}
        {/* oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex */}
        {preview && <pre ref={text} tabIndex={0} aria-labelledby="nw-ai">{preview.text}</pre>}
        {!preview && !error && <p className="nw-soft">{t("preview.making")}</p>}
        {error && <div role="alert"><p>{say(error.message)}</p><button type="button" className="nw-button" onClick={retry}>{t("action.retry")}</button></div>}
      </section>
    </div>
  );
}

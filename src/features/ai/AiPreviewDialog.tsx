import { useEffect, useId, useRef, useState } from "react";
import type { AiPreview, AppError, FindingRef } from "../../../docs/stage1/contracts/ipc.ts";
import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { type TextKey, useSpeech } from "../../i18n/texts.ts";
import { call, toAppError } from "../../ipc/client.ts";
import "./ai.css";

interface AiPreviewDialogProps {
  /** ask: a text to be sent to an AI. copy: a text to be copied. */
  kind: "ask" | "copy";
  mode: HomeSnapshot["mode"];
  about: FindingRef;
  onClose: () => void;
}

interface Written {
  preview: AiPreview | null;
  error: AppError | null;
}

const MAKING: Written = { preview: null, error: null };

/** Rust writes the text that is shown. The window composes nothing. */
function usePreview({ serviceId, findingId, openedAt }: FindingRef, question: string): Written & { retry: () => void } {
  const [written, setWritten] = useState(MAKING);
  const [tries, setTries] = useState(0);
  useEffect(() => {
    let isOn = true;
    const keep = (next: Written): void => { if (isOn) setWritten(next); };
    call("ai_preview", { serviceId, findingId, openedAt, question, logSampleIds: [] })
      .then((preview) => keep({ preview, error: null }), (error: unknown) => keep({ preview: null, error: toAppError(error) }));
    return () => { isOn = false; };
  }, [serviceId, findingId, openedAt, question, tries]);
  const retry = (): void => {
    setWritten(MAKING);
    setTries(tries + 1);
  };
  return { ...written, retry };
}

/** The text is shown before anything happens to it. Sending is not possible yet, and what is copied is what is shown. */
export function AiPreviewDialog({ kind, mode, about, onClose }: AiPreviewDialogProps) {
  const { t, say } = useSpeech();
  const { preview, error, retry } = usePreview(about, t("preview.ask"));
  const [copied, setCopied] = useState<TextKey | null>(null);
  const dialog = useRef<HTMLDialogElement>(null);
  const text = useRef<HTMLPreElement>(null);
  const copyButton = useRef<HTMLButtonElement>(null);
  const id = useId();
  useEffect(() => { dialog.current?.showModal(); }, []);

  const copy = async (): Promise<void> => {
    if (!preview) return;
    // The same words are only read out again after they were gone.
    setCopied(null);
    try {
      await navigator.clipboard.writeText(preview.text);
      setCopied("preview.copied");
    } catch {
      if (text.current) getSelection()?.selectAllChildren(text.current);
      setCopied("preview.copy_failed");
    }
  };
  const tryAgain = (): void => {
    // The pressed button goes away, so the focus moves to one that stays.
    copyButton.current?.focus();
    retry();
  };
  return (
    <dialog ref={dialog} className="ai-dialog" aria-labelledby={`${id}-title`} onClose={onClose}>
      <h2 id={`${id}-title`} className="title">{t(kind === "ask" ? "preview.send_title" : "preview.copy_title")}</h2>
      {/* A long text scrolls, so the keyboard must be able to reach it. */}
      {/* oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex */}
      {preview && <pre ref={text} tabIndex={0} aria-labelledby={`${id}-title`}>{preview.text}</pre>}
      {!preview && !error && <p className="ai-waiting soft">{t("preview.making")}</p>}
      {error && <div className="ai-problem"><p role="alert">{say(error.message)}</p><button type="button" className="button" onClick={tryAgain}>{t("action.retry")}</button></div>}
      <p className="small soft">{t("preview.names")}</p>
      <p className="small soft">{kind === "ask" && `${t("ui.ai_unchanged")}. `}{t("ui.ai_note")}</p>
      <div className="ai-actions">
        {kind === "ask" && <button type="button" className="button main" aria-disabled="true" aria-describedby={`${id}-why`}>{t("preview.send")}</button>}
        <button ref={copyButton} type="button" className={kind === "copy" ? "button main" : "button"} aria-disabled={!preview} onClick={copy}>{t("action.copy_for_ai")}</button>
        <button type="button" className="button" onClick={() => dialog.current?.close()}>{t("action.close")}</button>
      </div>
      {kind === "ask" && <p id={`${id}-why`} className="small soft">{t(mode === "demo" ? "preview.demo" : "preview.not_ready")}</p>}
      <output className="ai-copied">{copied && t(copied)}</output>
    </dialog>
  );
}

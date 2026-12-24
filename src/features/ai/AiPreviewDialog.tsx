import { useEffect, useId, useRef, useState } from "react";
import type { AiPreview, AppError, FindingRef } from "../../../docs/stage1/contracts/ipc.ts";
import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { type TextKey, useSpeech } from "../../i18n/texts.ts";
import { call, toAppError } from "../../ipc/client.ts";
import "./ai.css";

interface AiPreviewDialogProps {
  /** ask: AI에게 보낼 글, copy: 복사할 글 */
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

/** 보일 글을 Rust에 만들어 달라고 한다. 화면은 글을 짓지 않는다. */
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

/** 보낼 글을 먼저 보인다. 보내기는 아직 꺼져 있고, 복사는 보인 글 그대로 한다. */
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
    // 같은 말을 다시 알리려면 먼저 비워야 한다.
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
    // 누른 단추가 사라지므로 남아 있는 단추로 초점을 옮긴다.
    copyButton.current?.focus();
    retry();
  };
  return (
    <dialog ref={dialog} className="ai-dialog" aria-labelledby={`${id}-title`} onClose={onClose}>
      <h2 id={`${id}-title`} className="title">{t(kind === "ask" ? "preview.send_title" : "preview.copy_title")}</h2>
      {/* 길면 스크롤되므로 키보드로도 닿아야 한다. */}
      {/* oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex */}
      {preview && <pre ref={text} tabIndex={0} aria-labelledby={`${id}-title`}>{preview.text}</pre>}
      {!preview && !error && <p className="ai-waiting soft">{t("preview.making")}</p>}
      {error && <div className="ai-problem"><p role="alert">{say(error.message)}</p><button type="button" className="button" onClick={tryAgain}>{t("action.retry")}</button></div>}
      <p className="small soft">{t("preview.names")}</p>
      <p className="small soft">{t("ui.ai_note")}</p>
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

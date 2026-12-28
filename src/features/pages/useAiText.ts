import { type RefObject, useEffect, useRef, useState } from "react";
import type { AiPreview, AppError, FindingRef } from "../../../docs/stage1/contracts/ipc.ts";
import type { TextKey } from "../../i18n/texts.ts";
import { call, toAppError } from "../../ipc/client.ts";

export interface AiText {
  preview: AiPreview | null;
  error: AppError | null;
  retry: () => void;
  /** Copies what is shown, and nothing else */
  copy: () => void;
  told: TextKey | null;
  text: RefObject<HTMLPreElement | null>;
}

interface Written { of: string; preview: AiPreview | null; error: AppError | null }

/** The text for an AI. Rust writes and masks it, the window composes nothing. Without a problem nothing is asked. */
export function useAiText(about: FindingRef | null, question: string): AiText {
  const [written, setWritten] = useState<Written | null>(null);
  const [told, setTold] = useState<{ of: string; key: TextKey } | null>(null);
  const [tries, setTries] = useState(0);
  const text = useRef<HTMLPreElement>(null);
  const wanted = about && JSON.stringify([about, question, tries]);
  useEffect(() => {
    if (wanted === null) return undefined;
    let isOn = true;
    const [ref, asked] = JSON.parse(wanted) as [FindingRef, string];
    const keep = (preview: AiPreview | null, error: AppError | null): void => { if (isOn) setWritten({ of: wanted, preview, error }); };
    call("ai_preview", { ...ref, question: asked, logSampleIds: [] }).then((preview) => keep(preview, null), (error: unknown) => keep(null, toAppError(error)));
    return () => {
      isOn = false;
      // Whoever comes back to the page has not copied anything yet.
      setTold(null);
    };
  }, [wanted]);
  const now = written?.of === wanted ? written : null;
  const copy = (): void => {
    if (!now?.preview || wanted === null) return;
    // The same words are only read out again after they were gone.
    setTold(null);
    const tell = (key: TextKey): void => setTold({ of: wanted, key });
    const select = (): void => {
      if (text.current) getSelection()?.selectAllChildren(text.current);
      tell("preview.copy_failed");
    };
    // Without a clipboard at all the call itself fails.
    Promise.resolve(now.preview.text).then((words) => navigator.clipboard.writeText(words)).then(() => tell("preview.copied"), select);
  };
  return { preview: now?.preview ?? null, error: now?.error ?? null, retry: () => setTries(tries + 1), copy, told: told?.of === wanted ? told.key : null, text };
}

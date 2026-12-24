import { useRef } from "react";
import type { AppError } from "../../docs/stage1/contracts/ipc.ts";
import { Button } from "../components/Button.tsx";
import { useRescueFocus } from "../hooks/useRescueFocus.ts";
import { useUpdates } from "../hooks/useUpdates.ts";
import { useSpeech } from "../i18n/texts.ts";
import { Frame } from "./Frame.tsx";
import { UpdateNotice } from "./UpdateNotice.tsx";

/** 저장된 자료를 열지 못했을 때. 다시 해도 소용없는 실패에는 버튼을 두지 않는다. 고친 새 판이 있으면 여기서도 설치할 수 있다. */
export function StartFailed({ error, isRetrying, onRetry }: { error: AppError; isRetrying: boolean; onRetry: () => void }) {
  const { t, say } = useSpeech();
  const main = useRef<HTMLElement>(null);
  const updates = useUpdates();
  useRescueFocus(updates.ready !== null, () => main.current?.focus());
  return (
    <Frame tone="critical" headline={t("start.failed")} detail={say(error.message)} mainRef={main}>
      {error.retryable && <div className="row"><Button look="main" isBusy={isRetrying} onPress={onRetry}>{t("action.retry")}</Button></div>}
      <div className="notices" aria-live="polite"><UpdateNotice updates={updates} /></div>
    </Frame>
  );
}

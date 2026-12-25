import { useState } from "react";
import type { Finding, HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { useSpeech } from "../../i18n/texts.ts";
import { call } from "../../ipc/client.ts";
import { AiPreviewDialog } from "../ai/AiPreviewDialog.tsx";
import { Icon } from "../sheet/Icon.tsx";
import { canFold, refOf } from "./findings.ts";
import { Refused } from "./Refused.tsx";
import { useCommand } from "./useCommand.ts";

interface ActionsProps {
  serviceId: string;
  snapshot: HomeSnapshot;
  finding: Finding;
  /** Beside the answer, where not everything may fit: opens the place that says all of it. */
  onMore?: () => void;
}

/** What one can do about a problem. None of it changes the service, and none tells how to repair it. */
export function Actions({ serviceId, snapshot, finding, onMore }: ActionsProps) {
  const { t, say } = useSpeech();
  const [asking, setAsking] = useState<"ask" | "copy" | null>(null);
  const { isBusy, error, run } = useCommand();
  const ref = refOf(serviceId, finding);
  const docs = onMore ? finding.docs.slice(0, 1) : finding.docs;
  const fold = (folded: boolean): void => run(() => call("finding_fold", { ...ref, folded }));
  return (
    <>
      <div className="answer-actions">
        <button type="button" className="home-main" onClick={() => setAsking("ask")}>{t("action.ask_ai")}</button>
        <button type="button" className="home-second action-copy" onClick={() => setAsking("copy")}>{t("action.copy_for_ai")}</button>
        {docs.map(({ labelKey, url }) => {
          const name = say({ key: labelKey });
          return <button key={url} type="button" className="home-quiet action-docs" title={name} aria-label={`${t("action.open_docs")}: ${name}`} onClick={() => run(() => call("link_open", { url }))}>{onMore ? <><span className="long">{t("action.open_docs")}</span><span className="short">{t("home.docs")}</span></> : name}<Icon name="out" /></button>;
        })}
        {!onMore && finding.foldedAt === null && canFold(finding) && <button type="button" className="home-second" aria-disabled={isBusy} onClick={() => fold(true)}>{t("action.fold")}</button>}
        {!onMore && finding.foldedAt !== null && <button type="button" className="home-second" aria-disabled={isBusy} onClick={() => fold(false)}>{t("action.unfold")}</button>}
        {onMore && <button type="button" className="home-second action-more" data-focus="more" onClick={onMore}>{t("home.more")}</button>}
      </div>
      <Refused error={error} />
      {asking && <AiPreviewDialog kind={asking} mode={snapshot.mode} about={ref} onClose={() => setAsking(null)} />}
    </>
  );
}

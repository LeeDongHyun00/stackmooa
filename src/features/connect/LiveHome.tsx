import type { ReactNode } from "react";
import type { ServiceSummary } from "../../../docs/stage1/contracts/ipc.ts";
import { Notice } from "../../components/Notice.tsx";
import { useHome } from "../../hooks/useHome.ts";
import { useRescueFocus } from "../../hooks/useRescueFocus.ts";
import { useSpeech } from "../../i18n/texts.ts";
import { Frame } from "../../screens/Frame.tsx";
import { Home } from "../../screens/Home.tsx";

/** The map of the person's own service. Until the first picture is here it says that nothing is known yet. */
export function LiveHome({ service, tools, notices, focusMain }: { focusMain: () => void; service: ServiceSummary; tools: ReactNode; notices: ReactNode }) {
  const { t, say } = useSpeech();
  const { update, error, isLate } = useHome(service.id);
  // The first picture is another screen: what had the focus is gone with the page that waited.
  useRescueFocus(update === null, focusMain);
  if (!update) {
    return (
      <Frame tone="unknown" headline={t(error ? "connect.home.failed" : "connect.home.waiting")} detail={t(error ? "connect.home.failed_body" : "connect.home.waiting_body")} tools={tools}>
        <div className="notices" aria-live="polite">{error && error.code !== "not_found" && <Notice tone="unknown" title={say(error.message)} />}{notices}</div>
      </Frame>
    );
  }
  const late = isLate && <Notice tone="unknown" title={t("ui.old_picture")}><p>{t("ui.old_picture_body")}</p></Notice>;
  return <Home serviceId={service.id} snapshot={update.snapshot} name={service.name} tools={tools} notices={<>{late}{notices}</>} />;
}

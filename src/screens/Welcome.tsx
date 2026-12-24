import { useCallback, useRef, useState } from "react";
import type { AppStart } from "../../docs/stage1/contracts/ipc.ts";
import { Button } from "../components/Button.tsx";
import { Notice } from "../components/Notice.tsx";
import { useRescueFocus } from "../hooks/useRescueFocus.ts";
import type { SettingsControl } from "../hooks/useSettings.ts";
import { useStillOpen } from "../hooks/useStillOpen.ts";
import { useUpdates } from "../hooks/useUpdates.ts";
import { useSpeech } from "../i18n/texts.ts";
import { Frame } from "./Frame.tsx";
import { SettingsDrawer } from "./SettingsDrawer.tsx";
import { UpdateNotice } from "./UpdateNotice.tsx";

interface WelcomeProps {
  start: AppStart;
  control: SettingsControl;
}

/** 연결한 서비스가 없을 때의 화면. 지켜보는 것이 없으므로 괜찮다고 말하지 않는다. */
export function Welcome({ start, control }: WelcomeProps) {
  const { t } = useSpeech();
  const [isSettingsOpen, setIsSettingsOpen] = useState(false);
  const main = useRef<HTMLElement>(null);
  const stillOpen = useStillOpen(start.stillOpenNotice);
  const updates = useUpdates();
  const { forgetProblem } = control;
  const closeSettings = useCallback(() => {
    setIsSettingsOpen(false);
    forgetProblem();
  }, [forgetProblem]);
  const focusMain = (): void => main.current?.focus();
  useRescueFocus(stillOpen.isShown, focusMain);
  useRescueFocus(updates.ready !== null, focusMain);
  return (
    <>
      <Frame
        tone="unknown" headline={t("welcome.headline")} detail={t("welcome.detail")} mainRef={main} aside={<div className="welcome-picture" aria-hidden="true" />}
        tools={<Button onPress={() => setIsSettingsOpen(true)}>{t("action.settings")}</Button>}
        shore={t("settings.version", { version: { type: "text", value: start.version } })}
      >
        <div className="notices" aria-live="polite">
          {stillOpen.isShown && (
            <Notice tone="info" title={t("notice.still_open.title")} actions={<Button onPress={stillOpen.dismiss}>{t("action.got_it")}</Button>}>
              <p>{t("notice.still_open.body")}</p>
            </Notice>
          )}
          <UpdateNotice updates={updates} />
        </div>
      </Frame>
      {isSettingsOpen && <SettingsDrawer version={start.version} control={control} updates={updates} onClose={closeSettings} />}
    </>
  );
}

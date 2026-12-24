import { useCallback, useState } from "react";
import type { AppStart } from "../../docs/stage1/contracts/ipc.ts";
import { Button } from "../components/Button.tsx";
import { Notice } from "../components/Notice.tsx";
import { DemoHome } from "../features/demo/DemoHome.tsx";
import { useDemo } from "../features/demo/useDemo.ts";
import { useRescueFocus } from "../hooks/useRescueFocus.ts";
import type { SettingsControl } from "../hooks/useSettings.ts";
import { useStillOpen } from "../hooks/useStillOpen.ts";
import { useUpdates } from "../hooks/useUpdates.ts";
import { useSpeech } from "../i18n/texts.ts";
import { SettingsDrawer } from "./SettingsDrawer.tsx";
import { UpdateNotice } from "./UpdateNotice.tsx";
import { Welcome } from "./Welcome.tsx";

interface ReadyProps {
  start: AppStart;
  control: SettingsControl;
  focusMain: () => void;
}

/** Picks the screen once the settings are read, and keeps what every screen shares: the settings drawer and what the app says about itself. */
export function Ready({ start, control, focusMain }: ReadyProps) {
  const { t, say } = useSpeech();
  const [isSettingsOpen, setIsSettingsOpen] = useState(false);
  const stillOpen = useStillOpen(start.stillOpenNotice);
  const updates = useUpdates();
  const demo = useDemo();
  const { forgetProblem } = control;
  const closeSettings = useCallback(() => {
    setIsSettingsOpen(false);
    forgetProblem();
  }, [forgetProblem]);
  useRescueFocus(stillOpen.isShown, focusMain);
  useRescueFocus(updates.ready !== null, focusMain);
  // The button that opened the demo, and the one that ended it, are gone with their screen.
  useRescueFocus(demo.snapshot === null, focusMain);
  useRescueFocus(demo.snapshot !== null, focusMain);

  const tools = <Button onPress={() => setIsSettingsOpen(true)}>{t("action.settings")}</Button>;
  const notices = (
    <>
      {demo.snapshot && demo.problem && <Notice tone="unknown" title={say(demo.problem.message)} />}
      {stillOpen.isShown && (
        <Notice tone="info" title={t("notice.still_open.title")} actions={<Button onPress={stillOpen.dismiss}>{t("action.got_it")}</Button>}>
          <p>{t("notice.still_open.body")}</p>
        </Notice>
      )}
      <UpdateNotice updates={updates} />
    </>
  );
  return (
    <>
      {demo.snapshot && demo.playhead
        ? <DemoHome snapshot={demo.snapshot} playhead={demo.playhead} demo={demo} tools={tools} notices={notices} />
        : <Welcome version={start.version} tools={tools} notices={notices} demo={demo} />}
      {isSettingsOpen && <SettingsDrawer version={start.version} control={control} updates={updates} onClose={closeSettings} />}
    </>
  );
}

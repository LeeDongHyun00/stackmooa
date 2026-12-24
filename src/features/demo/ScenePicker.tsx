import { useRef } from "react";
import type { DemoSummary } from "../../../docs/stage1/contracts/ipc.ts";
import { Button } from "../../components/Button.tsx";
import { Drawer } from "../../components/Drawer.tsx";
import { Notice } from "../../components/Notice.tsx";
import { useRescueFocus } from "../../hooks/useRescueFocus.ts";
import { useSpeech } from "../../i18n/texts.ts";
import { inPixels } from "./PlayBar.tsx";
import type { DemoControl } from "./useDemo.ts";
import type { Scenes } from "./useScenes.ts";

interface ScenePickerProps {
  scenes: Scenes;
  currentId: string;
  onPick: DemoControl["pick"];
  onClose: () => void;
}

export function ScenePicker({ scenes: { all, isReading, problem, retry }, currentId, onPick, onClose }: ScenePickerProps) {
  const { t, say } = useSpeech();
  const lists = useRef<HTMLDivElement>(null);
  // Once the list is read, the button that asked for it again is gone.
  useRescueFocus(problem !== null, () => lists.current?.querySelector("button")?.focus());
  const forRecording = all?.filter((one) => one.recording !== null) ?? [];
  const list = (scenes: DemoSummary[]) => (
    <ul className="scenes">{scenes.map((scene) => <Scene key={scene.id} scene={scene} isCurrent={scene.id === currentId} onPick={onPick} />)}</ul>
  );
  return (
    <Drawer title={t("play.scenes")} onClose={onClose}>
      {problem && (
        <Notice tone="unknown" title={t("play.scenes_failed")} actions={<Button isBusy={isReading} onPress={retry}>{t("action.retry")}</Button>}>
          <p>{say(problem)}</p>
        </Notice>
      )}
      <output className="small soft">{isReading && t("play.scenes_reading")}</output>
      <div className="scene-lists" ref={lists}>
        {all && list(all.filter((one) => one.recording === null))}
        {forRecording.length > 0 && <h3 className="scene-title">{t("play.recording")}</h3>}
        {forRecording.length > 0 && list(forRecording)}
      </div>
    </Drawer>
  );
}

interface SceneProps {
  scene: DemoSummary;
  isCurrent: boolean;
  onPick: DemoControl["pick"];
}

function Scene({ scene: { id, title, summary, durationMs, recording }, isCurrent, onPick }: SceneProps) {
  const { t, say, show } = useSpeech();
  return (
    <li>
      <button
        type="button" className="scene" aria-current={isCurrent}
        onClick={(event) => {
          // Closing the dialog, not just removing it, gives the focus back to the button that opened it.
          event.currentTarget.closest("dialog")?.close();
          onPick(id, recording !== null);
        }}
      >
        <span className="scene-title">{say(title)}</span>
        <span className="small">{say(summary)}</span>
        {recording && <span className="small">{t("play.recording_size", inPixels(recording))}</span>}
        <span className="small soft">{show({ type: "ms", value: durationMs })}</span>
      </button>
    </li>
  );
}

import { useRef } from "react";
import { Button } from "../../components/Button.tsx";
import { Drawer } from "../../components/Drawer.tsx";
import { Notice } from "../../components/Notice.tsx";
import { useRescueFocus } from "../../hooks/useRescueFocus.ts";
import { useSpeech } from "../../i18n/texts.ts";
import type { Scenes } from "./useScenes.ts";

interface ScenePickerProps {
  scenes: Scenes;
  currentId: string;
  onPick: (scenarioId: string) => void;
  onClose: () => void;
}

export function ScenePicker({ scenes: { all, problem, retry }, currentId, onPick, onClose }: ScenePickerProps) {
  const { t, say, show } = useSpeech();
  const list = useRef<HTMLUListElement>(null);
  // Once the list is read, the button that asked for it again is gone.
  useRescueFocus(problem !== null, () => list.current?.querySelector("button")?.focus());
  return (
    <Drawer title={t("play.scenes")} onClose={onClose}>
      {problem && <Notice tone="unknown" title={say(problem)} actions={<Button onPress={retry}>{t("action.retry")}</Button>} />}
      <ul className="scenes" ref={list}>
        {all?.map(({ id, title, summary, durationMs }) => (
          <li key={id}>
            <button
              type="button" className="scene" aria-current={id === currentId}
              onClick={(event) => {
                // Closing the dialog, not just removing it, gives the focus back to the button that opened it.
                event.currentTarget.closest("dialog")?.close();
                onPick(id);
              }}
            >
              <span className="scene-title">{say(title)}</span>
              <span className="small">{say(summary)}</span>
              <span className="small soft">{show({ type: "ms", value: durationMs })}</span>
            </button>
          </li>
        ))}
      </ul>
    </Drawer>
  );
}

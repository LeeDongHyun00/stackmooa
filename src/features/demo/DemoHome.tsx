import { type ReactNode, useCallback, useState } from "react";
import { DEMO_SERVICE_ID } from "../../../docs/stage1/contracts/demo.ts";
import { Button } from "../../components/Button.tsx";
import { useHome } from "../../hooks/useHome.ts";
import { useRescueFocus } from "../../hooks/useRescueFocus.ts";
import { useSpeech } from "../../i18n/texts.ts";
import { Frame } from "../../screens/Frame.tsx";
import { Home } from "../../screens/Home.tsx";
import { PlayBar } from "./PlayBar.tsx";
import { ScenePicker } from "./ScenePicker.tsx";
import type { DemoControl, Playhead } from "./useDemo.ts";
import { useScenes } from "./useScenes.ts";
import "./demo.css";

interface DemoHomeProps {
  playhead: Playhead;
  demo: DemoControl;
  /** The app's own buttons in the header */
  tools: ReactNode;
  notices: ReactNode;
  focusMain: () => void;
}

/** The home screen of the demo service with the play bar under it. Everything on it comes from Rust. */
export function DemoHome({ playhead, demo, tools, notices, focusMain }: DemoHomeProps) {
  const { t, say } = useSpeech();
  const { snapshot, error } = useHome(DEMO_SERVICE_ID);
  const scenes = useScenes();
  const [isChoosing, setIsChoosing] = useState(false);
  const stopChoosing = useCallback(() => setIsChoosing(false), []);
  // The button that opened the demo is gone, so the keyboard needs a new place to go on from.
  useRescueFocus(snapshot === null && error === null, focusMain);
  const allTools = <><Button onPress={demo.stop}>{t("play.stop")}</Button>{tools}</>;
  const { id } = playhead.state;
  return (
    <div className="demo">
      {snapshot
        // A new scene starts with nothing opened or picked.
        ? <Home key={id} serviceId={DEMO_SERVICE_ID} snapshot={snapshot} tools={allTools} notices={notices} />
        : (
          <Frame tone="unknown" headline={error ? say(error.message) : t("play.opening")} detail="" tools={<div className="home-tools">{allTools}</div>}>
            <div className="notices" aria-live="polite">{notices}</div>
          </Frame>
        )}
      <PlayBar playhead={playhead} scene={scenes.all?.find((one) => one.id === id)} onControl={demo.control} onChoose={() => setIsChoosing(true)} />
      {isChoosing && <ScenePicker scenes={scenes} currentId={id} onPick={demo.start} onClose={stopChoosing} />}
    </div>
  );
}

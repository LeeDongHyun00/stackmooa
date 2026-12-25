import { type ReactNode, useCallback, useState } from "react";
import { DEMO_SERVICE_ID } from "../../../docs/stage1/contracts/demo.ts";
import { Button } from "../../components/Button.tsx";
import { useSpeech } from "../../i18n/texts.ts";
import { Home } from "../../screens/Home.tsx";
import { PlayBar } from "./PlayBar.tsx";
import { ScenePicker } from "./ScenePicker.tsx";
import type { DemoControl, Shown } from "./useDemo.ts";
import { sceneAfter, useScenes } from "./useScenes.ts";
import "./demo.css";

interface DemoHomeProps {
  shown: Shown;
  demo: DemoControl;
  /** The app's own buttons in the header */
  tools: ReactNode;
  notices: ReactNode;
}

/** The home screen of the demo service with the play bar under it. Everything on it comes from Rust. */
export function DemoHome({ shown: { snapshot, playhead }, demo, tools, notices }: DemoHomeProps) {
  const { t, say } = useSpeech();
  const scenes = useScenes();
  const [isChoosing, setIsChoosing] = useState(false);
  const stopChoosing = useCallback(() => setIsChoosing(false), []);
  const { id, service } = playhead.state;
  return (
    <div className="demo">
      {/* A new scene starts with nothing opened or picked. */}
      <Home key={id} serviceId={DEMO_SERVICE_ID} snapshot={snapshot} name={service === null ? undefined : say(service)} tools={<><Button onPress={demo.stop}>{t("play.stop")}</Button>{tools}</>} notices={notices} />
      <PlayBar playhead={playhead} next={scenes.all ? sceneAfter(scenes.all, id) : undefined} demo={demo} onChoose={() => setIsChoosing(true)} />
      {isChoosing && <ScenePicker scenes={scenes} currentId={id} onPick={demo.pick} onClose={stopChoosing} />}
    </div>
  );
}

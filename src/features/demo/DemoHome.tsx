import { type ReactNode, useCallback, useState } from "react";
import { DEMO_SERVICE_ID } from "../../../docs/stage1/contracts/demo.ts";
import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { Button } from "../../components/Button.tsx";
import { useSpeech } from "../../i18n/texts.ts";
import { Home } from "../../screens/Home.tsx";
import { PlayBar } from "./PlayBar.tsx";
import { ScenePicker } from "./ScenePicker.tsx";
import type { DemoControl, Playhead } from "./useDemo.ts";
import { useScenes } from "./useScenes.ts";
import "./demo.css";

interface DemoHomeProps {
  snapshot: HomeSnapshot;
  playhead: Playhead;
  demo: DemoControl;
  /** The app's own buttons in the header */
  tools: ReactNode;
  notices: ReactNode;
}

/** The home screen of the demo service with the play bar under it. Everything on it comes from Rust. */
export function DemoHome({ snapshot, playhead, demo, tools, notices }: DemoHomeProps) {
  const { t } = useSpeech();
  const scenes = useScenes();
  const [isChoosing, setIsChoosing] = useState(false);
  const stopChoosing = useCallback(() => setIsChoosing(false), []);
  const { id } = playhead.state;
  return (
    <div className="demo">
      {/* A new scene starts with nothing opened or picked. */}
      <Home key={id} serviceId={DEMO_SERVICE_ID} snapshot={snapshot} tools={<><Button onPress={demo.stop}>{t("play.stop")}</Button>{tools}</>} notices={notices} />
      <PlayBar playhead={playhead} scene={scenes.all?.find((one) => one.id === id)} onControl={demo.control} onChoose={() => setIsChoosing(true)} />
      {isChoosing && <ScenePicker scenes={scenes} currentId={id} onPick={demo.pick} onClose={stopChoosing} />}
    </div>
  );
}

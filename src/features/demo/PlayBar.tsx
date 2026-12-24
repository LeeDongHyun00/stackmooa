import type { DemoAction, DemoSummary } from "../../../docs/stage1/contracts/ipc.ts";
import { Button } from "../../components/Button.tsx";
import { useSpeech } from "../../i18n/texts.ts";
import type { Playhead } from "./useDemo.ts";
import { usePosition } from "./usePosition.ts";

interface PlayBarProps {
  playhead: Playhead;
  /** undefined until the list of scenes is read */
  scene: DemoSummary | undefined;
  onControl: (action: DemoAction) => void;
  onChoose: () => void;
}

const clock = (ms: number): string => {
  const seconds = Math.floor(ms / 1000);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
};

/** What is happening in the scene, and the buttons to play it. */
export function PlayBar({ playhead, scene, onControl, onChoose }: PlayBarProps) {
  const { t, say } = useSpeech();
  const { playing, caption } = playhead.state;
  return (
    <section className="play-bar" aria-label={t("play.bar")}>
      <div className="play-buttons">
        <Button onPress={() => onControl(playing ? "pause" : "play")}>{t(playing ? "play.pause" : "play.play")}</Button>
        <Button onPress={() => onControl("restart")}>{t("play.restart")}</Button>
      </div>
      <div className="play-words">
        {scene && <p className="small soft">{say(scene.title)}</p>}
        <p className="play-caption" aria-live="polite">{say(caption)}</p>
      </div>
      {scene && <Progress playhead={playhead} durationMs={scene.durationMs} />}
      <Button onPress={onChoose}>{t("play.scenes")}</Button>
    </section>
  );
}

/** Apart from the bar, so that only this is drawn again while time passes. */
function Progress({ playhead, durationMs }: { playhead: Playhead; durationMs: number }) {
  const { t } = useSpeech();
  const position = usePosition(playhead, durationMs);
  const text = `${clock(position)} / ${clock(durationMs)}`;
  return (
    <div className="play-time">
      <progress aria-label={t("play.progress")} aria-valuetext={text} max={durationMs} value={position} />
      <span className="small soft" aria-hidden="true">{text}</span>
    </div>
  );
}

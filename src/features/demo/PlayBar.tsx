import { useRef } from "react";
import type { RecordingSize } from "../../../docs/stage1/contracts/demo.ts";
import type { MessageParam } from "../../../docs/stage1/contracts/common.ts";
import type { DemoSummary } from "../../../docs/stage1/contracts/ipc.ts";
import { Button } from "../../components/Button.tsx";
import { useRescueFocus } from "../../hooks/useRescueFocus.ts";
import { useSpeech } from "../../i18n/texts.ts";
import type { DemoControl, Playhead } from "./useDemo.ts";
import { usePosition } from "./usePosition.ts";

interface PlayBarProps {
  playhead: Playhead;
  /** The scene to go on with. undefined until the list of scenes is read */
  next: DemoSummary | undefined;
  demo: Pick<DemoControl, "control" | "pick" | "isChanging" | "refused" | "forgetRefused">;
  onChoose: () => void;
}

const clock = (ms: number): string => {
  const seconds = Math.floor(ms / 1000);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
};

/** Sizes are written without a thousands separator, as everywhere else. */
export const inPixels = ({ width, height }: RecordingSize): Record<string, MessageParam> => ({
  width: { type: "text", value: String(width) },
  height: { type: "text", value: String(height) },
});

/** What is happening in the scene, and the buttons to play it. At the end the way on comes first. */
export function PlayBar({ playhead, next, demo, onChoose }: PlayBarProps) {
  const { t, say } = useSpeech();
  const { playing, title, caption, atMs, durationMs } = playhead.state;
  const isOver = !playing && atMs >= durationMs;
  const buttons = useRef<HTMLDivElement>(null);
  const focusFirst = () => buttons.current?.querySelector("button")?.focus();
  const hasScenes = !isOver || next !== undefined;
  // A button that is gone hands the keyboard to the first one of the bar.
  useRescueFocus(demo.refused !== null, focusFirst);
  useRescueFocus(hasScenes, focusFirst);
  return (
    <section className="play-bar" aria-label={t("play.bar")}>
      <Note tooSmallFor={playhead.state.tooSmallFor} refused={demo.refused} onDone={demo.forgetRefused} />
      <div className="play-buttons" ref={buttons}>
        {/* One button through the whole scene, so that it keeps the keyboard when the scene ends and when the next one starts. */}
        <Main isOver={isOver} playing={playing} next={next} demo={demo} onChoose={onChoose} />
        <Button onPress={() => demo.control("restart")}>{t("play.restart")}</Button>
      </div>
      <div className="play-words">
        <p className="small soft">
          {say(title)} <output className="play-wait">{demo.isChanging && `· ${t("play.changing")}`}</output>
        </p>
        <p className="play-caption" aria-live="polite">{say(caption)}</p>
      </div>
      <div className="play-time">
        {!isOver && <Progress playhead={playhead} durationMs={durationMs} />}
        <output className="small soft">{isOver && t("play.over")}</output>
      </div>
      {hasScenes && <Button onPress={onChoose}>{t("play.scenes")}</Button>}
    </section>
  );
}

function Main({ isOver, playing, next, demo, onChoose }: { isOver: boolean; playing: boolean } & Omit<PlayBarProps, "playhead">) {
  const { t } = useSpeech();
  if (!isOver) return <Button onPress={() => demo.control(playing ? "pause" : "play")}>{t(playing ? "play.pause" : "play.play")}</Button>;
  // Without the list of scenes the way on is the list itself.
  if (!next) return <Button look="main" onPress={onChoose}>{t("play.scenes")}</Button>;
  return (
    <Button look="main" isBusy={demo.isChanging} onPress={() => demo.pick(next.id, false)}>
      {t("play.next", { title: { type: "message", value: next.title } })}
    </Button>
  );
}

interface NoteProps {
  tooSmallFor: RecordingSize | null;
  refused: DemoControl["refused"];
  onDone: () => void;
}

/** Stands at the buttons it is about, not among the notices of the service, where it would look like a part of the scene. */
function Note({ tooSmallFor, refused, onDone }: NoteProps) {
  const { t, say } = useSpeech();
  return (
    <div className="play-note" aria-live="polite">
      {tooSmallFor && <p>{t("play.too_small", inPixels(tooSmallFor))}</p>}
      {refused && (
        <div className="play-refused">
          <p><strong>{t(refused.what === "scene" ? "play.scene_failed" : "play.press_failed")}</strong> {say(refused.error.message)}</p>
          <Button onPress={onDone}>{t("action.got_it")}</Button>
        </div>
      )}
    </div>
  );
}

/** Apart from the bar, so that only this is drawn again while time passes. */
function Progress({ playhead, durationMs }: { playhead: Playhead; durationMs: number }) {
  const { t } = useSpeech();
  const position = usePosition(playhead, durationMs);
  const text = `${clock(position)} / ${clock(durationMs)}`;
  return (
    <>
      <progress aria-label={t("play.progress")} aria-valuetext={text} max={durationMs} value={position} />
      <span className="small soft" aria-hidden="true">{text}</span>
    </>
  );
}

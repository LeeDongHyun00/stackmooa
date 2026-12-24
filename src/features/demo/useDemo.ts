import { useCallback, useEffect, useState } from "react";
import type { Message } from "../../../docs/stage1/contracts/common.ts";
import type { DemoAction, DemoState } from "../../../docs/stage1/contracts/ipc.ts";
import { call, listenTo, toAppError } from "../../ipc/client.ts";

/** The scene the first screen opens with. */
const FIRST_SCENE = "normal";
/** The one scene that is made for recording. Rust gives the window the size its file asks for. */
const RECORDING_SCENE = "recording";

/** Where Rust said the scene was, and when it said so on the clock of this window */
export interface Playhead {
  state: DemoState;
  heardAt: number;
}

interface Opened {
  isStarting: boolean;
  /** null while the first screen is shown */
  playhead: Playhead | null;
  /** Why the last press did nothing */
  problem: Message | null;
}

export interface DemoControl extends Opened {
  start: (scenarioId?: string) => void;
  control: (action: DemoAction) => void;
  stop: () => void;
}

const CLOSED: Opened = { isStarting: false, playhead: null, problem: null };

const heardNow = (state: DemoState): Playhead => ({ state, heardAt: performance.now() });

export function useDemo(): DemoControl {
  const [opened, setOpened] = useState(CLOSED);
  // Rust moves the scene on. An event about a scene that was left behind is too late.
  useEffect(() => listenTo("demo-state", (state) => {
    setOpened((now) => (now.playhead?.state.id === state.id ? { ...now, playhead: heardNow(state) } : now));
  }), []);
  const start = useCallback((scenarioId = FIRST_SCENE) => {
    setOpened((now) => ({ ...now, isStarting: true, problem: null }));
    call("demo_start", { scenarioId, recording: scenarioId === RECORDING_SCENE }).then(
      (state) => setOpened({ isStarting: false, playhead: heardNow(state), problem: null }),
      (error: unknown) => setOpened((now) => ({ ...now, isStarting: false, problem: toAppError(error).message })),
    );
  }, []);
  const control = useCallback((action: DemoAction) => {
    // What changed comes as an event. The answer itself could arrive after a newer event and take the bar back.
    call("demo_control", { action }).then(
      () => setOpened((now) => ({ ...now, problem: null })),
      (error: unknown) => setOpened((now) => ({ ...now, problem: toAppError(error).message })),
    );
  }, []);
  const isPlaying = opened.playhead?.state.playing ?? false;
  // Rust sees the window being closed to the tray and, on Windows, minimized. On macOS only the page learns that it was minimized.
  useEffect(() => {
    if (!isPlaying) return undefined;
    const pauseWhenHidden = () => { if (document.hidden) control("pause"); };
    document.addEventListener("visibilitychange", pauseWhenHidden);
    return () => document.removeEventListener("visibilitychange", pauseWhenHidden);
  }, [isPlaying, control]);
  const stop = useCallback(() => {
    setOpened(CLOSED);
    // Leaving must always work. A demo that Rust failed to forget is replaced by the next one.
    call("demo_stop", {}).catch(() => undefined);
  }, []);
  return { ...opened, start, control, stop };
}

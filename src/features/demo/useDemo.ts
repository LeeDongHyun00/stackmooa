import { useCallback, useEffect, useRef, useState } from "react";
import { DEMO_SERVICE_ID } from "../../../docs/stage1/contracts/demo.ts";
import type { AppError, DemoAction, DemoState } from "../../../docs/stage1/contracts/ipc.ts";
import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { useHome } from "../../hooks/useHome.ts";
import { call, listenTo, toAppError } from "../../ipc/client.ts";

/** The scene the first screen opens with. */
const FIRST_SCENE = "normal";
/** The one scene that is made for recording. Rust gives the window the size its file asks for. */
const RECORDING_SCENE = "recording";
/** From the press to the first picture. After that the demo is ended and the first screen says so. */
const OPENS_WITHIN_MS = 8000;
/** How long a new start waits for the answer to the stop before it */
const STOPS_WITHIN_MS = 2000;

/** Where Rust said the scene was, and when it said so on the clock of this window */
export interface Playhead {
  state: DemoState;
  heardAt: number;
}

interface Asked {
  isStarting: boolean;
  /** Rust runs a scene, but its first screen may still be on its way. */
  playhead: Playhead | null;
  problem: AppError | null;
}

export interface DemoControl {
  /** From the press on the first screen until the first picture is here */
  isOpening: boolean;
  /** null while the demo is not open */
  snapshot: HomeSnapshot | null;
  playhead: Playhead | null;
  /** Why the demo did not open or, inside it, why the last press did nothing */
  problem: AppError | null;
  /** Opens the demo from the first screen. */
  start: () => void;
  /** Changes the scene inside the demo. The one that runs stays until the new one has started. */
  pick: (scenarioId: string) => void;
  control: (action: DemoAction) => void;
  stop: () => void;
}

const CLOSED: Asked = { isStarting: false, playhead: null, problem: null };

/** "Not found" alone does not say what is missing. Here it is always the demo. */
const inWords = (error: AppError): AppError => (error.code === "not_found" ? { ...error, message: { key: "play.not_found" } } : error);

const heardNow = (state: DemoState): Playhead => ({ state, heardAt: performance.now() });

export function useDemo(): DemoControl {
  const [asked, setAsked] = useState(CLOSED);
  // Rust says "demo-state" right before every new picture, so each new playhead is news of one.
  const { snapshot, error } = useHome(asked.playhead ? DEMO_SERVICE_ID : null, asked.playhead);
  const reason = asked.problem ?? error;
  const problem = reason && inWords(reason);
  const cannotOpen = error !== null && !snapshot;

  // Starts and stops are numbered. An answer that is older than the last stop or the last answer comes too late to count.
  const count = useRef(0);
  const settled = useRef(0);
  // A new start waits until Rust has answered the stop before it. Otherwise a late stop would end the newer demo.
  const ending = useRef<Promise<unknown>>(Promise.resolve());

  // Rust moves the scene on. An event about a scene that was left behind is too late.
  useEffect(() => listenTo("demo-state", (state) => {
    setAsked((now) => (now.playhead?.state.id === state.id ? { ...now, playhead: heardNow(state) } : now));
  }), []);
  const tellRustToStop = useCallback(() => {
    // A demo that Rust failed to forget is replaced by the next one.
    const stopped = call("demo_stop", {}).catch(() => undefined);
    ending.current = Promise.race([stopped, new Promise((done) => { setTimeout(done, STOPS_WITHIN_MS); })]);
  }, []);

  // Rust started the demo, but the window cannot listen to it. It must not run on for nobody.
  useEffect(() => { if (cannotOpen) tellRustToStop(); }, [cannotOpen, tellRustToStop]);

  const ask = useCallback(async (scenarioId: string) => {
    count.current += 1;
    const number = count.current;
    const settle = (change: Partial<Asked>) => {
      if (number <= settled.current) return;
      settled.current = number;
      setAsked((now) => ({ ...now, ...change, isStarting: number !== count.current }));
    };
    await ending.current;
    // It was ended before Rust heard of it.
    if (number <= settled.current) return;
    try {
      const state = await call("demo_start", { scenarioId, recording: scenarioId === RECORDING_SCENE });
      settle({ playhead: heardNow(state), problem: null });
    } catch (reason) {
      settle({ problem: toAppError(reason) });
    }
  }, []);
  const start = useCallback(() => {
    setAsked({ ...CLOSED, isStarting: true });
    ask(FIRST_SCENE);
  }, [ask]);
  const pick = useCallback((scenarioId: string) => {
    setAsked((now) => ({ ...now, isStarting: true, problem: null }));
    ask(scenarioId);
  }, [ask]);
  const control = useCallback((action: DemoAction) => {
    // What changed comes as an event. The answer itself could arrive after a newer event and take the bar back.
    // After the end nobody waits for the answer any more.
    const answered = (reason: AppError | null) => setAsked((now) => (now.playhead ? { ...now, problem: reason } : now));
    call("demo_control", { action }).then(() => answered(null), (reason: unknown) => answered(toAppError(reason)));
  }, []);
  const isPlaying = !cannotOpen && (asked.playhead?.state.playing ?? false);
  // Rust sees the window being closed to the tray and, on Windows, minimized. On macOS only the page learns that it was minimized.
  useEffect(() => {
    if (!isPlaying) return undefined;
    const pauseWhenHidden = () => { if (document.hidden) control("pause"); };
    document.addEventListener("visibilitychange", pauseWhenHidden);
    // It may have been hidden while the scene was starting.
    pauseWhenHidden();
    return () => document.removeEventListener("visibilitychange", pauseWhenHidden);
  }, [isPlaying, control]);
  const end = useCallback((why: AppError | null) => {
    // Leaving always works, whatever Rust answers.
    count.current += 1;
    settled.current = count.current;
    setAsked({ ...CLOSED, problem: why });
    tellRustToStop();
  }, [tellRustToStop]);
  const stop = useCallback(() => end(null), [end]);

  const isOpening = (asked.isStarting || asked.playhead !== null) && !snapshot && !problem;
  useEffect(() => {
    if (!isOpening) return undefined;
    const timer = setTimeout(() => end(toAppError(null)), OPENS_WITHIN_MS);
    return () => clearTimeout(timer);
  }, [isOpening, end]);
  return { isOpening, snapshot, playhead: asked.playhead, problem, start, pick, control, stop };
}

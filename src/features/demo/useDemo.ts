import { useCallback, useEffect, useRef, useState } from "react";
import { DEMO_SERVICE_ID } from "../../../docs/stage1/contracts/demo.ts";
import type { AppError, DemoAction, DemoState } from "../../../docs/stage1/contracts/ipc.ts";
import type { HomeSnapshot } from "../../../docs/stage1/contracts/screen.ts";
import { useHome } from "../../hooks/useHome.ts";
import { call, listenTo, toAppError } from "../../ipc/client.ts";

/** The scene the first screen opens with. */
const FIRST_SCENE = "normal";
/** From the press to the first picture, or to the start of another scene. After that the window says that it did not work. */
const OPENS_WITHIN_MS = 8000;
/** How long a new start waits for the answer to the stop before it */
const STOPS_WITHIN_MS = 2000;
/** How long after its last moment a scene may take to say that it is over, before the window asks */
const ENDS_WITHIN_MS = 2500;

/** Where Rust said the scene was, and when it said so on the clock of this window */
export interface Playhead {
  state: DemoState;
  heardAt: number;
}

/** A picture with the state it belongs to. The window shows the two only together. */
export interface Shown {
  playhead: Playhead;
  snapshot: HomeSnapshot;
}

/** A press inside the demo that did not work */
export interface Refused {
  what: "press" | "scene";
  error: AppError;
}

interface Asked {
  isStarting: boolean;
  /** The scene that was picked and has not started yet */
  picked: string | null;
  /** The newest word from Rust. Its picture may still be on its way. */
  heard: Playhead | null;
  /** Why the demo did not open */
  problem: AppError | null;
  refused: Refused | null;
}

export interface DemoControl {
  /** From the press on the first screen until the first picture is here */
  isOpening: boolean;
  /** null while the demo is not open */
  shown: Shown | null;
  /** Another scene was picked, but the one before it still shows. */
  isChanging: boolean;
  /** Something did not arrive. What shows may be out of date. */
  isLate: boolean;
  problem: AppError | null;
  refused: Refused | null;
  /** Opens the demo from the first screen. */
  start: () => void;
  /** Changes the scene inside the demo. The one that runs stays until the new one is here. */
  pick: (scenarioId: string, recording: boolean) => void;
  control: (action: DemoAction) => void;
  forgetRefused: () => void;
  stop: () => void;
}

const CLOSED: Asked = { isStarting: false, picked: null, heard: null, problem: null, refused: null };

/** "Not found" alone does not say what is missing. Here it is always the demo. */
const inWords = (error: AppError): AppError => (error.code === "not_found" ? { ...error, message: { key: "play.not_found" } } : error);

/** Runs and pictures are numbered in Rust. Of two states in the same run with the same picture, the later event is the newer one. */
function isNewer(next: DemoState, last: DemoState, isEvent: boolean): boolean {
  const order = next.run - last.run || next.picture - last.picture;
  return order > 0 || (isEvent && order === 0);
}

/** What Rust says, as an answer or as an event. The order in which the two arrive is not certain, so the numbers decide. */
function hear(now: Asked, state: DemoState, isEvent: boolean): Asked {
  if (now.heard && !isNewer(state, now.heard.state, isEvent)) return now;
  return {
    ...now,
    heard: { state, heardAt: performance.now() },
    isStarting: false,
    picked: state.id === now.picked ? null : now.picked,
    refused: state.id === now.heard?.state.id ? now.refused : null,
  };
}

/** Keeps the last picture that came together with its state. */
function useTogether(heard: Playhead | null, update: { picture: number; snapshot: HomeSnapshot } | null): Shown | null {
  const [last, setLast] = useState<Shown | null>(null);
  let shown = heard && last;
  if (heard && update && heard.state.picture === update.picture && (last?.playhead !== heard || last.snapshot !== update.snapshot)) {
    shown = { playhead: heard, snapshot: update.snapshot };
  }
  if (shown !== last) setLast(shown);
  return shown;
}

export function useDemo(): DemoControl {
  const [asked, setAsked] = useState(CLOSED);
  const { heard, picked, refused } = asked;
  const { update, error, isLate, askAgain } = useHome(heard ? DEMO_SERVICE_ID : null, heard?.state.picture);
  const shown = useTogether(heard, update);
  const reason = asked.problem ?? (shown ? null : error);
  const problem = reason && inWords(reason);
  const cannotOpen = error !== null && !shown;

  // Every start from the first screen and every stop begins a new visit. An answer that belongs to an earlier one comes too late to count.
  const visit = useRef(0);
  const picks = useRef(0);
  // A new start waits until Rust has answered the stop before it. Otherwise a late stop would end the newer demo.
  const ending = useRef<Promise<unknown>>(Promise.resolve());

  // While the demo opens, only the answer to the start counts: an event could still be about the demo before it.
  useEffect(() => listenTo("demo-state", (state) => {
    setAsked((now) => (now.heard ? hear(now, state, true) : now));
  }), []);
  const tellRustToStop = useCallback(() => {
    // A demo that Rust failed to forget is replaced by the next one.
    const stopped = call("demo_stop", {}).catch(() => undefined);
    ending.current = Promise.race([stopped, new Promise((done) => { setTimeout(done, STOPS_WITHIN_MS); })]);
  }, []);

  // Rust started the demo, but the window cannot listen to it. It must not run on for nobody.
  useEffect(() => { if (cannotOpen) tellRustToStop(); }, [cannotOpen, tellRustToStop]);

  const start = useCallback(() => {
    visit.current += 1;
    const mine = visit.current;
    setAsked({ ...CLOSED, isStarting: true });
    const change = (work: (now: Asked) => Asked) => { if (mine === visit.current) setAsked(work); };
    void ending.current.then(() => {
      // It was ended before Rust heard of it.
      if (mine !== visit.current) return;
      call("demo_start", { scenarioId: FIRST_SCENE, recording: false }).then(
        (state) => change((now) => hear(now, state, false)),
        (why: unknown) => change((now) => ({ ...now, isStarting: false, problem: toAppError(why) })),
      );
    });
  }, []);
  const refuse = useCallback((what: Refused["what"], why: unknown) => {
    // After the end nobody waits for the answer any more.
    setAsked((now) => (now.heard ? { ...now, picked: what === "scene" ? null : now.picked, refused: { what, error: inWords(toAppError(why)) } } : now));
  }, []);
  const pick = useCallback((scenarioId: string, recording: boolean) => {
    const mine = visit.current;
    picks.current += 1;
    const number = picks.current;
    setAsked((now) => ({ ...now, picked: scenarioId, refused: null }));
    call("demo_start", { scenarioId, recording }).then(
      (state) => { if (mine === visit.current) setAsked((now) => hear(now, state, false)); },
      (why: unknown) => { if (mine === visit.current && number === picks.current) refuse("scene", why); },
    );
  }, [refuse]);
  const send = useCallback((action: DemoAction) => {
    const mine = visit.current;
    call("demo_control", { action }).then(
      (state) => { if (mine === visit.current) setAsked((now) => (now.heard ? hear(now, state, false) : now)); },
      (why: unknown) => { if (mine === visit.current) refuse("press", why); },
    );
  }, [refuse]);
  const control = useCallback((action: DemoAction) => {
    // A refused scene stays until it is read: this press says nothing about it.
    setAsked((now) => (now.refused?.what === "press" ? { ...now, refused: null } : now));
    send(action);
  }, [send]);
  const forgetRefused = useCallback(() => setAsked((now) => ({ ...now, refused: null })), []);

  const isPlaying = !cannotOpen && (heard?.state.playing ?? false);
  // Rust sees the window being closed to the tray and, on Windows, minimized. On macOS only the page learns that it was minimized.
  useEffect(() => {
    if (!isPlaying) return undefined;
    const pauseWhenHidden = () => { if (document.hidden) send("pause"); };
    document.addEventListener("visibilitychange", pauseWhenHidden);
    // It may have been hidden while the scene was starting.
    pauseWhenHidden();
    return () => document.removeEventListener("visibilitychange", pauseWhenHidden);
  }, [isPlaying, send]);
  // The end and a pause by Rust may keep the picture, so no number shows that their event got lost.
  useEffect(() => {
    if (!isPlaying || !heard) return undefined;
    const left = heard.state.durationMs - heard.state.atMs - (performance.now() - heard.heardAt);
    let timer = setTimeout(function ask() {
      askAgain();
      timer = setTimeout(ask, ENDS_WITHIN_MS);
    }, Math.max(left, 0) + ENDS_WITHIN_MS);
    const askWhenSeen = () => { if (!document.hidden) askAgain(); };
    document.addEventListener("visibilitychange", askWhenSeen);
    return () => {
      clearTimeout(timer);
      document.removeEventListener("visibilitychange", askWhenSeen);
    };
  }, [isPlaying, heard, askAgain]);
  const end = useCallback((why: AppError | null) => {
    // Leaving always works, whatever Rust answers.
    visit.current += 1;
    setAsked({ ...CLOSED, problem: why });
    tellRustToStop();
  }, [tellRustToStop]);
  const stop = useCallback(() => end(null), [end]);

  const isOpening = (asked.isStarting || heard !== null) && !shown && !problem;
  useEffect(() => {
    if (!isOpening) return undefined;
    const timer = setTimeout(() => end(toAppError(null)), OPENS_WITHIN_MS);
    return () => clearTimeout(timer);
  }, [isOpening, end]);
  useEffect(() => {
    if (picked === null) return undefined;
    const timer = setTimeout(() => refuse("scene", null), OPENS_WITHIN_MS);
    return () => clearTimeout(timer);
  }, [picked, refuse]);
  const isChanging = picked !== null || (shown !== null && shown.playhead.state.id !== heard?.state.id);
  return { isOpening, shown, isChanging, isLate: isLate && shown !== null, problem, refused, start, pick, control, forgetRefused, stop };
}

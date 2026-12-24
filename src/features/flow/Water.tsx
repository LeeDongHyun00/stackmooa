import { useEffect, useRef } from "react";
import type { Route } from "./map.ts";
import { type Ink, paintDrops, paintProbe, pointAt } from "./paint.ts";
import { advance, paceOf, probeAt, startStream, stillDrops, type Stream } from "./water.ts";

interface WaterProps {
  width: number;
  height: number;
  routes: Route[];
  isStill: boolean;
  /** 바뀌면 색을 다시 읽는다. */
  theme: string;
}

/** 빠른 화면(120Hz 이상)에서도 이보다 자주 그리지 않는다. 60Hz에서는 한 번도 거르지 않는다. */
const LEAST_FRAME_MS = 12;
/** 창을 숨겼다 열었을 때 한꺼번에 흐르지 않게 한다. */
const LONGEST_STEP_SEC = 0.1;

function inkOf(canvas: HTMLCanvasElement): Ink {
  const style = getComputedStyle(canvas);
  return { water: style.getPropertyValue("--flow-drop").trim(), failed: style.getPropertyValue("--flow-drop-failed").trim() };
}

/** 화면 배율이 바뀌어도 점이 흐려지지 않게 캔버스를 실제 화소에 맞춘다. */
function fit(canvas: HTMLCanvasElement, context: CanvasRenderingContext2D, width: number, height: number): void {
  const scale = devicePixelRatio;
  const [w, h] = [Math.round(width * scale), Math.round(height * scale)];
  if (canvas.width !== w || canvas.height !== h) Object.assign(canvas, { width: w, height: h });
  context.setTransform(scale, 0, 0, scale, 0, 0);
}

/** 흐르는 요청. 점의 자리는 React가 모르게 두고, 창이 숨으면 멈춘다. */
export function Water({ width, height, routes, isStill, theme }: WaterProps) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const streams = useRef<ReadonlyMap<string, Stream>>(new Map());

  useEffect(() => {
    const element = canvas.current;
    const context = element?.getContext("2d");
    if (!element || !context) return undefined;
    const ink = inkOf(element);
    const paced = routes.map((route) => ({ route, pace: paceOf(route.flow, route.length) }));
    const clear = (): void => {
      fit(element, context, width, height);
      context.clearRect(0, 0, width, height);
    };

    if (isStill) {
      const paintStill = (): void => {
        clear();
        paintDrops(context, paced.map(({ route, pace }) => ({ route, drops: stillDrops(pace) })), ink);
      };
      paintStill();
      addEventListener("resize", paintStill);
      return () => removeEventListener("resize", paintStill);
    }

    let frame = 0;
    let last = performance.now();
    const probed = routes.find((route) => route.isProbed);
    const tick = (now: number): void => {
      frame = requestAnimationFrame(tick);
      if (now - last < LEAST_FRAME_MS) return;
      const passed = Math.min(LONGEST_STEP_SEC, (now - last) / 1000);
      last = now;
      const before = streams.current;
      streams.current = new Map(paced.map(({ route, pace }) => [route.id, advance(before.get(route.id) ?? startStream(Math.random), pace, passed, Math.random)]));
      clear();
      paintDrops(context, paced.map(({ route }) => ({ route, drops: streams.current.get(route.id)!.drops })), ink);
      const at = probed ? probeAt(now) : null;
      if (probed && at !== null) paintProbe(context, pointAt(probed.points, at), ink);
    };
    const followWindow = (): void => {
      cancelAnimationFrame(frame);
      last = performance.now();
      if (!document.hidden) frame = requestAnimationFrame(tick);
    };
    followWindow();
    document.addEventListener("visibilitychange", followWindow);
    return () => {
      cancelAnimationFrame(frame);
      document.removeEventListener("visibilitychange", followWindow);
    };
  }, [width, height, routes, isStill, theme]);

  return <canvas ref={canvas} className="flow-water" aria-hidden="true" />;
}

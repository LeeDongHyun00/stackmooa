// 미리보기에서 고른 것. 주소에 적어 두어 같은 화면을 다시 열거나 사진을 찍을 수 있다.
//   /preview.html?connect=paste&theme=dark&bar=off
//   /preview.html?connect=own-late&demo=open-table&step=2&bar=off
//   /preview.html?connect=new-own&demo=open-table&step=2&bar=off
//   /preview.html?demo=open-table&step=2&locale=en&theme=dark&motion=reduced&bar=off

import type { Locale, Motion, Theme } from "../../docs/stage1/contracts/ipc.ts";
import { STATES } from "../features/connect/states.tsx";
import type { NewState } from "./New.tsx";
import type { OwnState } from "./Own.tsx";
import { TESTED } from "../test/home.ts";

export interface View {
  /** A page of the way to the own service, or "none" for the home of a demo */
  connect: string;
  demo: string;
  /** 1부터 센다. */
  step: number;
  locale: Locale;
  theme: Theme;
  motion: Motion;
  /** 아래의 줄. on은 고르는 줄, play는 앱의 재생 줄이고 앱 머리의 버튼도 함께 보인다. */
  bar: "on" | "off" | "play";
}

/** The home of the own service. It shows the chosen scene. */
export const OWN: readonly string[] = ["own-waiting", "own-failed", "own-map", "own-late"] satisfies OwnState[];

/** The new window with the chosen scene: in the demo, on an own service, and with a day of people on it */
export const NEW: readonly string[] = ["new-demo", "new-own", "new-people"] satisfies NewState[];

export const CHOICES = { connect: ["none", ...Object.keys(STATES), ...OWN, ...NEW], locale: ["ko", "en"], theme: ["system", "light", "dark"], motion: ["system", "reduced"], bar: ["on", "off", "play"] } as const satisfies Record<string, readonly string[]>;

const oneOf = <Value extends string>(values: readonly Value[], wanted: string | null): Value => values.find((value) => value === wanted) ?? values[0]!;

export const stepCount = (demo: string): number => TESTED.find((one) => one.id === demo)?.steps.length ?? 1;

/** 모르는 값은 처음 값으로 바꾼다. */
export function readView(search: string): View {
  const query = new URLSearchParams(search);
  const demo = oneOf(["normal", ...TESTED.map((one) => one.id)], query.get("demo"));
  const step = Math.trunc(Number(query.get("step"))) || 1;
  return {
    connect: oneOf(CHOICES.connect, query.get("connect")), demo, step: Math.min(Math.max(step, 1), stepCount(demo)),
    locale: oneOf(CHOICES.locale, query.get("locale")), theme: oneOf(CHOICES.theme, query.get("theme")),
    motion: oneOf(CHOICES.motion, query.get("motion")), bar: oneOf(CHOICES.bar, query.get("bar")),
  };
}

export const writeView = (view: View): string => `?${new URLSearchParams({ ...view, step: String(view.step) })}`;

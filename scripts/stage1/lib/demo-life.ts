// What people did today in the shop of the demos: how many orders were saved, who signed in, when the last one was.
// The numbers are made up, but always the same, and they only grow while a demo plays. What each field means stands in contracts/life.ts.

import type { LifeAct, LifeKind, LifeStep, SignsOfLife } from "../../../docs/stage1/contracts/life.ts";
import { iso } from "./demo-data.ts";

const MINUTE = 60;
const HOUR = 3600;
const DAY = 24 * HOUR;
const STEP_SEC = 5 * MINUTE;
/** The demos play in Korea. */
const AHEAD_SEC = 9 * HOUR;

/** From this hour of the day on, so much of the busiest hour */
const BUSY: [from: number, share: number][] = [[0, 0.12], [7, 0.35], [9, 0.75], [14, 1], [23, 0.4]];
const busyAt = (hour: number): number => BUSY.findLast(([from]) => hour >= from)![1];

/** perHour: in the busiest hour. late: a part of the first one that is over at midnight, so that not all kinds begin together */
interface Habit { kind: LifeKind; name: string; perHour: number; late: number }
const SHOP: Habit[] = [
  { kind: "saved", name: "orders", perHour: 7, late: 0.8 },
  { kind: "saved", name: "reviews", perHour: 1.6, late: 0.3 },
  { kind: "sign_in", name: "password", perHour: 5, late: 0.6 },
  { kind: "sign_in", name: "provider", perHour: 3, late: 0.4 },
  { kind: "new_account", name: "", perHour: 0.8, late: 0.5 },
];

export const dayStartOf = (now: number): number => Math.floor((now + AHEAD_SEC) / DAY) * DAY - AHEAD_SEC;

/** The minutes in which something of this kind happened. A day is walked through minute by minute, and whenever a whole one is full, it happened. */
function minutesOf({ perHour, late }: Habit, from: number, to: number): number[] {
  const { found } = Array.from({ length: Math.floor((to - from) / MINUTE) }, (_, i) => from + i * MINUTE).reduce(({ part, found }, time) => {
    const next = part + (perHour * busyAt(((time + AHEAD_SEC) % DAY) / HOUR)) / 60;
    return next >= 1 ? { part: next - 1, found: [...found, time] } : { part: next, found };
  }, { part: late, found: [] as number[] });
  return found;
}

export function stepsOf(times: number[]): LifeStep[] {
  const starts = [...new Set(times.map((time) => Math.floor(time / STEP_SEC) * STEP_SEC))].toSorted((a, b) => a - b);
  return starts.map((start) => ({ at: iso(start), count: times.filter((time) => time >= start && time < start + STEP_SEC).length }));
}

function actOf(habit: Habit, dayStart: number, readTo: number): LifeAct {
  const today = minutesOf(habit, dayStart, readTo);
  const last = today.at(-1) ?? minutesOf(habit, dayStart - DAY, dayStart).at(-1)!;
  return { kind: habit.kind, name: habit.name, count: today.length, lastAt: iso(last), isLastKnown: true, isByServer: false, steps: stepsOf(today) };
}

/** Up to `readTo`, for a demo that stands at `now` */
export function shopLife(now: number, readTo: number): SignsOfLife {
  const dayStart = dayStartOf(now);
  const acts = SHOP.map((habit) => actOf(habit, dayStart, readTo));
  const saves: SignsOfLife["saves"] = acts.some((act) => act.kind === "saved" && act.count) ? { kind: "seen" } : { kind: "none_seen", counterFrom: null };
  return { dayStart: iso(dayStart), readTo: iso(readTo), isWhole: true, someMissing: false, saves, acts, table: { name: "orders", isChosen: false } };
}

/** A project hardly anybody uses: what happened in it is days ago. */
export function sleepyLife(now: number, readTo: number): SignsOfLife {
  const dayStart = dayStartOf(now);
  const earlier = (kind: LifeKind, name: string, ago: number): LifeAct => ({ kind, name, count: 0, lastAt: iso(dayStart - ago), isLastKnown: true, isByServer: false, steps: [] });
  return {
    dayStart: iso(dayStart), readTo: iso(readTo), isWhole: true, someMissing: false, saves: { kind: "none_seen", counterFrom: null },
    acts: [earlier("saved", "notes", 2 * DAY + 3 * HOUR), earlier("sign_in", "password", 2 * DAY + 3 * HOUR + 4 * MINUTE)], table: { name: "notes", isChosen: false },
  };
}

/** Saving goes through functions in the database, so nobody can see into which table. Signing in can be seen. */
export function quietLife(now: number, readTo: number, signIns: number[]): SignsOfLife {
  const steps = stepsOf(signIns);
  const act: LifeAct = { kind: "sign_in", name: "password", count: signIns.length, lastAt: iso(Math.max(...signIns)), isLastKnown: true, isByServer: false, steps };
  return { dayStart: iso(dayStartOf(now)), readTo: iso(readTo), isWhole: true, someMissing: false, saves: { kind: "only_functions" }, acts: [act], table: null };
}

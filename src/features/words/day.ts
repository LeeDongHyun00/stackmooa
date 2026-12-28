// Points in time that may lie on another day. The clock alone would be read as today.

import type { Speech } from "../../i18n/texts.ts";
import type { Locale } from "../../../docs/stage1/contracts/ipc.ts";

export const isSameDay = (one: string, other: string): boolean => new Date(one).toDateString() === new Date(other).toDateString();

export const dayOf = (at: string, locale: Locale): string => new Intl.DateTimeFormat(locale === "ko" ? "ko-KR" : "en-US", { month: "long", day: "numeric" }).format(new Date(at));

/** The clock, and the day before it when that is not the day of the picture */
export function whenWords(at: string, asOf: string, { locale, show }: Speech): string {
  const clock = show({ type: "time", value: at });
  if (isSameDay(at, asOf)) return clock;
  return `${dayOf(at, locale)}${locale === "ko" ? " " : ", "}${clock}`;
}

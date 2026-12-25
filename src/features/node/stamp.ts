// Words for points in time. The screen compares with asOf, never with the clock of the PC.

import type { Speech } from "../../i18n/texts.ts";
import type { NumberParam } from "./trendView.ts";

/** A time and its words. Drawn as <time>. */
export interface Stamp {
  at: string;
  text: string;
}

/** How long ago. Null for less than a second, and for a time ahead. */
export function ago(at: number, asOf: string): NumberParam | null {
  const seconds = Math.floor((Date.parse(asOf) - at) / 1000);
  return seconds >= 1 ? { type: "duration", value: seconds } : null;
}

/** When a value was read, so that a rare one does not look fresh */
export function readAt({ t }: Speech, at: number, asOf: string): Stamp {
  const duration = ago(at, asOf);
  return { at: new Date(at).toISOString(), text: duration ? t("node_card.read_ago", { duration }) : t("node_card.read_now") };
}

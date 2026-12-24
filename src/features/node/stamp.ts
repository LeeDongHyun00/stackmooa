// 때를 적는 말. 화면은 컴퓨터 시계를 보지 않고 asOf와 견준다.

import type { Speech } from "../../i18n/texts.ts";
import type { NumberParam } from "./trendView.ts";

/** 때와 그것을 말하는 글. 그릴 때 <time>으로 감싼다. */
export interface Stamp {
  at: string;
  text: string;
}

/** 얼마 전인지. 1초가 안 됐거나 앞선 때면 null */
export function ago(at: number, asOf: string): NumberParam | null {
  const seconds = Math.floor((Date.parse(asOf) - at) / 1000);
  return seconds >= 1 ? { type: "duration", value: seconds } : null;
}

/** 값을 읽은 때. 자주 읽지 않는 값이 방금 것처럼 보이지 않게 한다. */
export function readAt({ t }: Speech, at: number, asOf: string): Stamp {
  const duration = ago(at, asOf);
  return { at: new Date(at).toISOString(), text: duration ? t("node_card.read_ago", { duration }) : t("node_card.read_now") };
}

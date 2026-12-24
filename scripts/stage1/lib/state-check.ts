// 상태 한 줄의 앞뒤가 맞는지 본다. 장면 도구(scenes.ts)와 validate.ts가 함께 쓴다.

import type { TargetState } from "../../../docs/stage1/contracts/screen.ts";

/** 글로는 확인하지 못했다고 하면서 상태나 판단으로는 괜찮다고 하는 곳. 화면이 "정상"이라고 읽게 된다. */
export const falselyFine = (states: TargetState[]): string[] =>
  states.filter(({ summary, health, verdict }) => summary.key === "summary.unavailable" && (health !== "unknown" || verdict === "clear"))
    .map(({ target, health, verdict }) => `${target}: 확인하지 못했다고 하면서 health는 ${health}, verdict는 ${verdict}다`);

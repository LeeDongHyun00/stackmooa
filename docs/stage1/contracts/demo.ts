// StackMooa 공통 데이터 형식 v1 · 데모 시나리오(demo/*.json). expected는 규칙 엔진이 내야 할 답이다.
// src-tauri/src/contracts/demo.rs에서 만든 파일. 직접 고치지 않는다. 다시 만들기: npm run contracts

import type { IsoTime, CheckId, Message } from "./common.ts";
import type { IngestItem } from "./ingest.ts";
import type { Finding, EdgeFlow, TargetState, Headline } from "./screen.ts";

export type RecordingSize = { width: number; height: number };

export interface DemoScenario {
  schemaVersion: 1;
  id: string;
  title: Message;
  summary: Message;
  /** 보여 주려는 점검. 점검이 아닌 시나리오(정상, 트래픽 급증)는 null */
  checkId: CheckId | null;
  /** 값을 만들 때 쓴 난수 씨앗. 같은 씨앗이면 같은 장면이 나온다(DM-3). */
  seed: number;
  /** 재생 길이(ms) */
  durationMs: number;
  /** 재생을 시작하는 가상 시각 */
  startAt: IsoTime;
  /** 녹화용 창 크기. 없으면 창 크기를 바꾸지 않는다. */
  recording?: RecordingSize;
  steps: DemoStep[];
}

export interface DemoExpected {
  headline: Headline;
  flows: EdgeFlow[];
  /** 바뀐 것만이 아니라 이 시점의 전체 */
  states: TargetState[];
  findings: Finding[];
}

export interface DemoStep {
  /** 재생을 시작한 뒤 지난 시간(ms). 첫 단계는 0이다. */
  atMs: number;
  /** 이 단계의 가상 시각. HomeSnapshot.asOf가 된다. */
  asOf: IsoTime;
  /** 화면 아래 자막 */
  caption: Message;
  ingest: IngestItem[];
  expected: DemoExpected;
}

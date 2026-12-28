// StackMooa 공통 데이터 형식 v1 · 데모 시나리오(demo/*.json). expected는 규칙 엔진이 내야 할 답이다.
// src-tauri/src/contracts/demo.rs에서 만든 파일. 직접 고치지 않는다. 다시 만들기: npm run contracts

import type { IsoTime, CheckId, TargetId, Message, Label } from "./common.ts";
import type { IngestItem, FlowGroup, FlowNode, FlowEdge } from "./ingest.ts";
import type { Finding, EdgeFlow, TargetState, Headline, TimelineEntry, MonitorStatus, Glance, Trend, CoverageRow, CardFact, CardList } from "./screen.ts";
import type { SignsOfLife } from "./life.ts";

/** 데모의 서비스. 명령의 serviceId에 이것을 넣는다. */
export const DEMO_SERVICE_ID = "demo";

export type RecordingSize = { width: number; height: number };

export interface DemoScenario {
  schemaVersion: 1;
  id: string;
  title: Message;
  summary: Message;
  /** 이 장면의 서비스 이름. 없으면 데모 가게(`demo.service`)다. */
  service?: Message;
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

/** 이만큼 눌렀을 때의 화면. 누를 수 있는 것의 모든 조합이 하나씩 있다. */
export interface DemoTouched {
  /** 접은 문제의 ID. 정렬해 적는다. */
  folded: string[];
  /** "의도했어요"라고 답한 대상의 키. 정렬해 적는다. */
  intended: string[];
  headline: Headline;
  states: TargetState[];
  findings: Finding[];
  timeline: TimelineEntry[];
  glance: Glance;
}

/** TargetDetail에서 state와 findings를 뺀 것. 둘은 지금 고른 화면에서 가져온다. */
export interface DemoDetail {
  target: TargetId;
  label: Label;
  trends: Trend[];
  facts: CardFact[];
  lists: CardList[];
  coverage: CoverageRow[];
  consoleUrl: string | null;
  notes?: Message[];
}

export interface DemoExpected {
  groups: FlowGroup[];
  nodes: FlowNode[];
  edges: FlowEdge[];
  flows: EdgeFlow[];
  monitor: MonitorStatus;
  /** What people did today, as `life_today` answers it. null if the scene tells nothing of it. */
  life: SignsOfLife | null;
  /** 여기부터 timeline까지는 아무것도 누르지 않았을 때의 화면이다. */
  headline: Headline;
  /** 바뀐 것만이 아니라 이 시점의 전체 */
  states: TargetState[];
  findings: Finding[];
  timeline: TimelineEntry[];
  glance: Glance;
  /** 접거나 "의도했어요"라고 답했을 때의 화면. 누를 것이 없으면 빈 목록 */
  touched: DemoTouched[];
  /** 돌을 눌렀을 때의 카드 */
  details: DemoDetail[];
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

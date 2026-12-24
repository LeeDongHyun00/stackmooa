// StackMooa 공통 데이터 형식 v1 · 이름 목록(registry/*.json). 수집 정의, 규칙, 화면이 함께 쓰는 이름을 한곳에 모은다.
// src-tauri/src/contracts/registry.rs에서 만든 파일. 직접 고치지 않는다. 다시 만들기: npm run contracts

import type { ItemId, CheckId, StatusReason } from "./common.ts";
import type { TargetKind, BasisLevel } from "./rules.ts";

export interface Vocabulary {
  schemaVersion: 1;
  metrics: MetricEntry[];
  facts: FactEntry[];
  objectSets: ObjectSetEntry[];
}

/** 이 값을 어디에 쓰는지. flow: 흐름도, card: 노드 카드, rule: 규칙 */
export type Use = "flow" | "card" | "rule";

/** count: 칸 동안 센 값(더할 수 있다), gauge: 그 순간의 값(평균을 낸다) */
export type MetricKind = "count" | "gauge";

export type Unit = "bool" | "ms" | "days" | "hours" | "count" | "bytes" | "ratio";

export type MetricTarget = TargetKind | "edge";

export interface MetricEntry {
  name: string;
  kind: MetricKind;
  unit: Unit;
  on: MetricTarget[];
  /** 값을 나누는 꼬리표의 이름 */
  dims: string[];
  /** 이 꼬리표가 붙은 값은 전체를 대표하지 않는다. 꼬리표를 묻지 않은 읽기에서는 뺀다. */
  splits?: string[];
  uses: Use[];
  note: string;
}

export type FactType = "string" | "boolean";

export interface FactEntry {
  name: string;
  type: FactType;
  on: TargetKind[];
  uses: Use[];
  note: string;
}

export type ObjectSetEntry = { name: string; on: TargetKind[]; uses: Use[]; note: string };

export type Budgets = { schemaVersion: 1; note: string; budgets: Budget[] };

/** 남은 시간을 알려 주는 방식. Supabase는 남은 초, Vercel은 유닉스 초다. */
export type ResetHeader = "seconds_left" | "unix_seconds" | "none";

/** 요청 한도를 함께 쓰는 묶음 하나 */
export interface Budget {
  name: string;
  /** 공급자의 한도. 모르면 null */
  limitPerMin: number | null;
  /** 앱이 스스로 지키는 상한 */
  capPerMin: number;
  resetHeader: ResetHeader;
  scope: string;
  evidence: BasisLevel;
  /** 한 예산을 나눠 쓰는 몫(분당 횟수). 합은 capPerMin을 넘지 않는다. */
  shares?: Record<string, number>;
}

export const SCREENS = ["flow", "finding_card", "question_card", "node_card", "timeline", "coverage"] as const;
export type ScreenName = (typeof SCREENS)[number];

/** "이 앱이 아직 보지 않는 것". 문구는 `blind.<id>`다. */
export interface BlindSpotEntry {
  id: string;
  /** 언제 보기 시작하는가 */
  until: string;
}

/** 화면마다의 설명. 여섯 화면이 모두 있어야 한다. */
export interface ScreenNotes {
  flow: string;
  finding_card: string;
  question_card: string;
  node_card: string;
  timeline: string;
  coverage: string;
}

export interface ItemRegistry {
  schemaVersion: 1;
  note: string;
  items: ItemEntry[];
  checks: CheckEntry[];
  blindSpots: BlindSpotEntry[];
  screens: ScreenNotes;
}

/** 규칙으로 볼 수 없어 앱으로 확인하는 P0 항목. stage는 PRD 10장의 단계다. */
export type OutsidePromises = { stage: string; items: string[] };

/** PRD의 P0 약속을 낱개로 나눈 것(registry/promises.json, 7-2) */
export interface PromiseRegistry {
  schemaVersion: 1;
  note: string;
  promises: PromiseEntry[];
  outside: OutsidePromises[];
}

/** 아직 못 하는 약속. gap은 추적표의 번호다. */
export type EmptyPromise = { gap: string; stage: string };

export interface PromiseEntry {
  /** PRD의 항목 번호(예: IN-1, A-4) */
  item: string;
  text: string;
  /** 이 약속을 지키는 규칙. 화면의 말에 관한 약속이면 비어 있다. */
  rules: string[];
  /** 약속을 지키는지 보는 시험의 이름이나 앞 번호 */
  scenes: string[];
  empty?: EmptyPromise;
}

export interface ItemEntry {
  id: ItemId;
  /** 권한 점검(C-7)과 "확인 불가"를 기록하는 대상의 종류. 항목마다 하나다. */
  coverageOn: TargetKind;
  /** 이 항목을 못 읽으면 "확인 불가"로 보여 줄 대상. 대상마다 대표 항목은 하나뿐이다. */
  mainFor: TargetKind[];
  /** 결과가 보이는 대상 */
  showOn: TargetKind[];
  screens: ScreenName[];
  /** "해당 없음"이 되는 이유 */
  notApplicable: StatusReason[];
  /** 노드 카드(H-3)에 보여 줄 지표, 사실, 목록의 이름 */
  card: string[];
}

export interface CheckEntry {
  id: CheckId;
  /** 판단에 쓰는 감시 항목 */
  items: ItemId[];
  screens: ScreenName[];
}

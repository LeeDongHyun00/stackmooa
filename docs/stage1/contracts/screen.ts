// StackMooa 공통 데이터 형식 v1 · 화면이 받는 것. 화면은 이 형식만 알고, 공급자 API의 모양은 모른다.
// src-tauri/src/contracts/screen.rs에서 만든 파일. 직접 고치지 않는다. 다시 만들기: npm run contracts

import type { IsoTime, ItemId, NodeId, EdgeId, TargetId, Capability, Reading, Verdict, Severity, Confidence, Nature, StatusReason, MessageParam, Message, Label, DocLink } from "./common.ts";
import type { SourceKind, Provider, FlowGroup, FlowNode, FlowEdge, Quality, EventKind, ObjectLevel } from "./ingest.ts";
import type { SourceId } from "./rules.ts";

export type Counts = { part: number; of: number };

export interface EvidenceCompare {
  label: Message;
  value: MessageParam;
  windowSec: number | null;
  counts?: Counts;
}

export interface Evidence {
  label: Message;
  value: MessageParam;
  /** 몇 초 동안의 값인가. 구간이 없는 값(남은 날, 대상 수, 상태)은 null이다. 비율과 건수에 빠지면 형식 검사가 실패한다. */
  windowSec: number | null;
  /** 비교할 값. 예: "배포 전 0.3%" */
  compare?: EvidenceCompare;
  /** 요청 가운데의 비율이면 그 건수. 예: "124건 가운데 30건". 비율만 적으면 2건 가운데 1건과 200건 가운데 100건이 같아 보인다. */
  counts?: Counts;
  /** 누르면 추세를 보여 줄 지표 */
  metric?: string;
  target?: TargetId;
}

/** 의도했어요 / 아니요 / 잘 모르겠어요 (A-14) */
export const ANSWERS = ["intended", "not_intended", "unsure"] as const;
export type Answer = (typeof ANSWERS)[number];

export interface QuestionSubject {
  /** InventoryObject.key와 같다. 답은 이 키로 기억한다. */
  key: string;
  label: string;
  answer: Answer | null;
  answeredAt: IsoTime | null;
}

/** group: 남은 대상 전체에 한 번에 답할 수 있다(WARN). each: 하나씩만 답한다(ERROR). */
export type QuestionMode = "group" | "each";

export type IntentQuestion = { mode: QuestionMode; prompt: Message; subjects: QuestionSubject[] };

/** open: 진행 중, resolved: 정상화됨, accepted: 모두 "의도했어요"라고 답해 접어 둠(resolvedAt은 접은 때) */
export type FindingStatus = "open" | "resolved" | "accepted";

export interface Finding {
  /** 규칙 ID + 대상 + 묶음 키. 같은 문제가 이어지는 동안 바뀌지 않는다. */
  id: string;
  ruleId: string;
  source: SourceId;
  nature: Nature;
  /** 지금의 등급. 끝난 문제는 닫히기 직전의 등급이다. */
  severity: Severity;
  /** 열려 있는 동안 가장 높았던 등급. 타임라인은 이것으로 그린다. */
  peakSeverity: Severity;
  confidence: Confidence;
  status: FindingStatus;
  /** 흐름도에서 강조할 곳. 첫 번째가 대표 대상이다. */
  targets: TargetId[];
  /** 무슨 일 */
  title: Message;
  /**
   * 끝났다는 한 문장. 조건이 풀린 것을 확인하고 닫은 문제(resolved)에만 있다.
   * 대상이 사라져서 닫았거나 접어 둔 문제는 null이다. 정상으로 돌아왔다고 말할 근거가 없기 때문이다.
   */
  recovery: Message | null;
  /** 영향 */
  impact: Message;
  /** 무엇이 의심인가. 의심(suspected)일 때만 있다. 예: "배포 때문인지는 아직 몰라요". 잰 값은 의심하지 않는다. */
  doubt: Message | null;
  /**
   * 어떤 숫자를 보고 판단했는지. 첫 번째가 이 문제의 숫자다. 첫 문장, 길, 누른 카드가 모두 이것을 말한다.
   * 비교값은 문제가 열린 순간의 값을 그대로 둔다.
   */
  evidence: Evidence[];
  /** "공식 문서 열기" */
  docs: DocLink[];
  question: IntentQuestion | null;
  /** 함께 볼 이벤트 ID(예: 직전 배포) */
  relatedEventIds: string[];
  /** 앱이 알아챈 때(조건이 처음 참인 것을 본 때). 문제가 시작한 때가 아니다. 화면은 "오후 3:04에 알아챘어요"라고 적는다. */
  startedAt: IsoTime;
  /** 문제가 시작한 때. 자료가 알려 줄 때만 있다. 예: 공급자가 적은 장애의 시작 */
  beganAt: IsoTime | null;
  updatedAt: IsoTime;
  resolvedAt: IsoTime | null;
  /**
   * 사용자가 접어 둔 때(A-15). 접어 둔 문제는 홈의 문장, 카드, 개수와 알림에서 빠지고 노드 카드와 "접어 둔 일"에 남는다.
   * 미리 챙길 일이면서 위험이 아닐 때만 접을 수 있고, 등급이 오르면 null로 돌아간다.
   */
  foldedAt: IsoTime | null;
  /** "확인했어요"(9-3). 다시 알리지 않고 홈의 문장에서 경고로 말하지 않는다. 더 나빠지면 null로 돌아간다. */
  acknowledgedAt: IsoTime | null;
  /** 이때부터 이 문제가 아직 있는지 확인하지 못하고 있다. 화면은 "지금"이라고 말하지 않고, 재알림도 멈춘다(8-3). 확인하고 있으면 null */
  unconfirmedSince: IsoTime | null;
  /** 닫힌 지 1시간 안에 다시 열린 횟수(9-2). startedAt은 처음 열린 때 그대로다. */
  reopened: number;
}

/** measured: 잰 값, estimated: 나눠 짐작한 값, unknown: 이 플랜·구성에서는 셀 수 없음 */
export type FlowBasis = "measured" | "estimated" | "unknown";

/** 이 길을 물들인 문제의 숫자. Finding의 첫 근거와 같다. */
export interface RoadProblem {
  findingId: string;
  value: MessageParam;
  windowSec: number | null;
  counts?: Counts;
}

export interface EdgeFlow {
  edge: EdgeId;
  /** windowSec 동안의 분당 요청 수. 0은 "아무도 오지 않았다", null은 "알 수 없다"다. 화면은 둘을 다르게 보인다. */
  perMinute: number | null;
  /** 실패(500~599)한 몫. 0~1. 모르면 null이고 0%로 보이지 않는다. 거절한 요청(400~499)은 보통의 답이라 넣지 않는다. */
  errorRatio: number | null;
  /** errorRatio의 건수. errorRatio를 알 때만 있다. */
  counts?: Counts;
  latencyMs: number | null;
  /** 답이 오지 않아 끊긴(504) 몫. errorRatio에 이미 들어 있다. 셀 수 있는 길(사이트 → 함수)에만 있다. */
  timeoutRatio?: number;
  /** 위의 값이 몇 초 동안의 것인가. 보통 5분이고, 공급자가 더 긴 칸으로만 주면 그 칸의 길이다. */
  windowSec: number;
  /**
   * 선을 실패로 칠할까. 실패가 눈에 띄면서 구간 안에 3건 이상이거나, 값을 준 곳에 벌어진 문제가 있을 때만 참이다.
   * 거짓인데 실패율이 0보다 크면 몇 건 안 되거나 드문 실패다. 화면은 선을 물들이지 않고 조용한 표시만 한다.
   * 참인데 실패율이 null이면 "일부가 실패한다"는 것만 알고 얼마나인지는 모른다(사용자 → 사이트).
   */
  failing: boolean;
  /** 느린가. 도착하는 곳에 `sb-4.slow` 문제가 열려 있고, 이 길의 응답이 아직 그 규칙이 이어진다고 보는 기준(`holdWhen`)을 넘을 때만 참이다. 느리면 점이 천천히 간다. 504는 실패이지 느린 것이 아니다. */
  slow: boolean;
  basis: FlowBasis;
  /**
   * 실패하거나 느린 길에, 그 값을 잰 곳에 열린 문제가 있으면 그 문제의 숫자. 화면은 이 길의 5분 값 대신 이것을 적는다.
   * 같은 고장을 27%와 24%로 다르게 말하지 않는다.
   */
  problem?: RoadProblem;
  /** 한 번 열어 두고 오래 쓰는 길(실시간). 요청 수를 길에 적지 않으므로 perMinute이 null이어도 "알 수 없다"가 아니다. */
  lasting?: boolean;
}

/** 노드와 연결선에 붙는 상태. unknown은 "확인 불가"다. */
export const HEALTHS = ["ok", "info", "warning", "critical", "unknown"] as const;
export type Health = (typeof HEALTHS)[number];

export interface TargetState {
  target: TargetId;
  health: Health;
  /** 이 대상이 괜찮은지 판단했는가. clear가 아니면 "문제 없어요"라고 말하지 않는다. */
  verdict: Verdict;
  /** clear와 firing이면 null, 그 밖에는 꼭 채운다. */
  reason: StatusReason | null;
  confidence: Confidence;
  /** 노드를 누르면 맨 위에 보이는 한 문장(H-3) */
  summary: Message;
  findingIds: string[];
}

/** calm: 괜찮음, change: 달라진 점 있음, warning, critical, unknown: 판단할 자료가 모자람, starting: 아직 읽는 중 */
export const TONES = ["calm", "change", "warning", "critical", "unknown", "starting"] as const;
export type Tone = (typeof TONES)[number];

/** openedAt: 같은 이름의 문제 가운데 몇 번째인지(9-5). Finding.startedAt과 같다. */
export type HeadlineLink = { kind: "finding"; id: string; openedAt: IsoTime } | { kind: "time"; at: IsoTime; target: TargetId };

export interface Headline {
  tone: Tone;
  message: Message;
  /** 덧붙이는 한 문장. 예: "미리 챙길 일이 2개 있어요" */
  detail: Message | null;
  link: HeadlineLink | null;
}

export type FindingEventKind = "finding.opened" | "finding.resolved";

/** 밖에서 일어난 이벤트이거나, 문제가 열리고 닫힌 일 */
export type TimelineKind = EventKind | FindingEventKind;

export interface TimelineEntry {
  id: string;
  kind: TimelineKind;
  at: IsoTime;
  endAt: IsoTime | null;
  target: TargetId;
  severity: Severity;
  message: Message;
  findingId: string | null;
  /** findingId가 있으면 그 문제가 처음 열린 시각. 둘로 지난번의 문제를 찾는다(9-5). */
  openedAt: IsoTime | null;
}

/** partial: 채울 수 없는 곳(unseen)이 남음 */
export type Backfill = "running" | "done" | "partial";

/** 앱이 꺼져 있던 시간과, 지난 기록을 채워 다시 판단한 결과(1-6) */
export interface OffGap {
  from: IsoTime;
  to: IsoTime;
  backfill: Backfill;
  /** "꺼져 있는 동안 있었던 일". 이미 끝난 것이라 알림은 보내지 않는다. */
  findings: Finding[];
  /** 지난 기록이 없어 되짚지 못한 대상(Vercel 함수, 사이트 접속) */
  unseen: TargetId[];
}

export type ChannelKind = "discord" | "slack" | "os";

export type BrokenChannel = { kind: ChannelKind; problem: Message };

export interface CoverageCounts {
  on: number;
  unavailable: number;
  needsSetup: number;
  unsupported: number;
  notApplicable: number;
}

/** 감시 상태(H-4, D-4, C-7) */
export interface MonitorStatus {
  /** 홈의 답에 꼭 필요한 수집 가운데 가장 늦은 것이 성공한 시각 */
  lastCheckedAt: IsoTime | null;
  /** 앱이 꺼져 있던 시간. 사용자가 확인하면 null이 된다. */
  offGap: OffGap | null;
  /** PC 시계가 서버보다 몇 초 빠른가. 2분 안이면 null. 앱은 서버 시각에 맞춰 판단하고 화면에 알린다. */
  clockSkewSec: number | null;
  /** 보낼 수 없게 된 알림 채널. 없으면 빈 배열 */
  brokenChannels: BrokenChannel[];
  /** "평소를 배우는 중"이면 남은 날 수, 다 배웠으면 null */
  learningDaysLeft: number | null;
  counts: CoverageCounts;
  /** One for each provider on the map, in the order of the map */
  providers: ProviderCheck[];
}

/** When a provider last answered */
export interface ProviderCheck {
  provider: Provider;
  /**
   * Of the values the home screen needs from this provider, the oldest last success. null if one of them was never read, or if none is
   * read at all. The app's own look at the site is no answer of a provider and doesn't count.
   */
  lastCheckedAt: IsoTime | null;
}

/** 한 곳의 지난 1시간. 조용한 날에 무엇을 보고 괜찮다고 하는지 보여 준다. 곳을 더한 합계는 없다. 한 번 누른 것을 여러 번 세게 된다. */
export interface PlaceHour {
  place: NodeId;
  start: IsoTime;
  stepSec: number;
  /** 칸마다의 요청 수. 읽지 못한 칸은 null이고 0으로 치지 않는다. */
  requests: (number | null)[];
  /** 읽은 칸에서 실패(500~599)한 수. 모르면 null */
  failures: number | null;
  /** 평소의 분당 요청 수. 평소를 배우는 중이면 null */
  usualPerMinute: number | null;
  /** 1시간을 다 읽었고 급증과 급감 규칙의 기준 안일 때만 참이다. 거짓이면 화면은 평소와 견준 말을 하지 않는다. */
  isAsUsual: boolean;
}

/**
 * The last hour of one place whose requests are counted, cell by cell, up to now. A place without counts has none. There is no sum over places.
 *
 * A cell is one of four, and nobody may mix them up:
 * - a number, also 0: it was read.
 * - null, and it ends after `readTo`: not yet. If the place stands in `Glance.unread`, it can't be read now.
 * - null, and it ends at `readTo` or before: it was not read, and won't be.
 * - no hour for the place at all: its requests are not counted, or never were so far.
 */
export interface CountedHour {
  place: NodeId;
  /** The beginning of the first cell. The last cell holds the time the picture was made, or ends with it. */
  start: IsoTime;
  /** 60: there are 60 cells. 300: 12. 3600, if there is only one value an hour: 2, the last whole hour and the running one. */
  stepSec: number;
  requests: (number | null)[];
  /** As many cells as `requests`. Failures (500 to 599). null where they weren't read together with the requests, also if the requests are known. */
  failed: (number | null)[];
  /** The end of the newest value that was read. It can lie before `start`. */
  readTo: IsoTime;
  /** 평소의 분당 요청 수. 평소를 배우는 중이면 null */
  usualPerMinute: number | null;
  /** As in `PlaceHour`. Only then may the screen compare with the usual. */
  isAsUsual: boolean;
}

/** 확인하지 못한 곳 하나와 그 까닭 */
export interface UnreadPlace {
  place: NodeId;
  reason: StatusReason;
  /** When the place was last read: nothing is known of it since then. null if it was never read, or if nobody can tell. */
  since: IsoTime | null;
}

/** 홈의 문장 옆에 적을 수 있는 것. 여기 없는 것은 화면이 스스로 셈하지 않는다. */
export interface Glance {
  /** 살펴보는 곳(판단하는 규칙이 있는 곳)의 수. fine과 opens를 더한 수와 같을 때만 "모두 이상 없어요"라고 한다. */
  watched: number;
  /** 판단을 마쳤고 이상이 없는 곳. "잘 되고 있어요"라고 부를 수 있는 것은 이뿐이다. */
  fine: NodeId[];
  /** 열리기는 하지만 들어온 요청의 일부가 뒤에서 실패하는 사이트. "문제 없어요"가 아니라 "열려요"라고만 한다. */
  opens: NodeId[];
  unread: UnreadPlace[];
  /** Goes away once the window reads `hours`. */
  hour: PlaceHour | null;
  /** In the order of `nodes` */
  hours: CountedHour[];
  /** The place the small ring shows, always one of `hours`: the one the headline speaks of, or else the first of a fixed order. null if there is none. */
  ring: NodeId | null;
}

export interface HomeSnapshot {
  schemaVersion: 1;
  mode: SourceKind;
  /** 화면이 "지금"으로 여기는 시각. 화면은 컴퓨터 시계를 직접 보지 않는다. */
  asOf: IsoTime;
  headline: Headline;
  groups: FlowGroup[];
  nodes: FlowNode[];
  edges: FlowEdge[];
  flows: EdgeFlow[];
  states: TargetState[];
  findings: Finding[];
  timeline: TimelineEntry[];
  glance: Glance;
  monitor: MonitorStatus;
}

export interface Trend {
  metric: string;
  label: Message;
  current: MessageParam | null;
  /** current가 몇 초 동안의 값인가. 한순간의 값이면 null. 이곳에 같은 지표를 말하는 문제가 열려 있으면 current와 windowSec은 그 문제의 것이다. */
  windowSec: number | null;
  usual: MessageParam | null;
  start: IsoTime;
  stepSec: number;
  values: (number | null)[];
  /** 하루 동안 늘거나 준 양. DB-6의 증가 속도에 쓴다. 24시간 전 값이 없거나 뜻이 없는 지표면 null */
  perDay: MessageParam | null;
  quality: Quality;
}

export interface CoverageRow {
  itemId: ItemId;
  target: TargetId;
  capability: Capability;
  reading: Reading | null;
  reason: StatusReason | null;
  missingPermissions: string[];
  lastSuccessAt: IsoTime | null;
  /** 이 항목으로 돌린 규칙들의 판단을 하나로 모은 것 */
  verdict: Verdict;
  /** clear와 firing이면 null */
  verdictReason: StatusReason | null;
}

/** 글자로 된 상태 하나(플랜, 백업 방식, DNS) */
export interface CardFact {
  fact: string;
  label: Message;
  /** 아직 모르면 null */
  value: MessageParam | null;
  at: IsoTime | null;
}

export interface CardGroup {
  groupKey: string;
  title: Message;
  level: ObjectLevel;
  subjects: string[];
}

/** 목록 하나(Advisors 결과, 노출 파일). 묶음마다 한 줄이다. */
export interface CardList {
  set: string;
  label: Message;
  /** 아직 읽지 못했으면 null. 0건이면 빈 배열이다. */
  groups: CardGroup[] | null;
  at: IsoTime | null;
}

export interface TargetDetail {
  target: TargetId;
  label: Label;
  state: TargetState;
  trends: Trend[];
  facts: CardFact[];
  lists: CardList[];
  findings: Finding[];
  coverage: CoverageRow[];
  /** 공급자 대시보드로 가는 링크. 허용한 도메인만 */
  consoleUrl: string | null;
  /** 흐름도에 그리지 않는 것을 알리는 문장: 볼 수 없는 연결, 있는지 모르는 까닭, 실시간을 연 횟수 */
  notes?: Message[];
}

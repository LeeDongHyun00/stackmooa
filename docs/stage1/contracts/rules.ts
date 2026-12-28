// StackMooa 공통 데이터 형식 v1 · 알림·점검 규칙(rules/*.json). 03-rules.md가 읽는 순서를 설명한다.
// src-tauri/src/contracts/rules.rs에서 만든 파일. 직접 고치지 않는다. 다시 만들기: npm run contracts

import type { ItemId, CheckId, SystemId, Severity, Confidence, Nature, StatusReason, DocLink } from "./common.ts";
import type { NodeKind, EventKind, Scalar, ObjectLevel } from "./ingest.ts";
import type { QuestionMode } from "./screen.ts";

export type RuleFile = { schemaVersion: 1; rules: Rule[] };

/** 감시 항목, 점검, 앱 자신의 규칙 가운데 하나 */
export type SourceId = ItemId | CheckId | SystemId;

export type GroupKind = "group.vercel" | "group.supabase";

/** 규칙이 볼 수 있는 대상의 종류. 노드 종류에 묶음(Vercel 프로젝트, Supabase 프로젝트)을 더한 것 */
export type TargetKind = NodeKind | GroupKind;

/** 값을 어디에서 읽을지. 생략하면 규칙이 보고 있는 대상(self) */
export type TargetRef = "self" | { kind: TargetKind };

export const AGGREGATIONS = ["sum", "avg", "max", "min", "last", "minutes", "checks", "misses"] as const;
export type Aggregation = (typeof AGGREGATIONS)[number];

export type SplitSide = "before" | "after";

/**
 * at은 "몇 초 전인지"를 담은 값의 이름이다. 그 시각의 앞이나 뒤만 본다. before는 그 시각에서 끝나는 windowSec 길이의 구간이다.
 * 그 값이 null이면 before는 null이고 after는 구간 전체다.
 */
export type Split = { at: string; side: SplitSide };

export type UsualPick = "max" | "min";

/** count: 개수, ageSec: 가장 최근 것이 몇 초 전인지, open: 아직 끝나지 않은 것의 개수 */
export type EventRead = "count" | "ageSec" | "open" | "openSec";

export type CoverageRead = "count" | "ageSec" | "readAgain";

/**
 * 이름 붙은 값 하나를 어떻게 구하는지. 모양마다의 뜻은 아래와 같다.
 *
 * - metric: 구간의 지표. 구간의 끝은 "지금"이 아니라 그 지표를 어디까지 읽었는지(읽은 끝)이고, offsetSec만큼 앞으로 옮긴다.
 *   구간의 80% 이상(minKnown으로 바꾼다)에 값이 있어야 계산하고, 읽은 끝이 10분(또는 칸 길이의 3배)보다 오래되면 "모름"이다.
 *   minutes는 값이 0보다 큰 칸의 수다. 1분 칸이면 분의 수와 같다. 1분보다 긴 칸(지난 기록을 채운 것)이 섞이면 어느 분인지 몰라 "모름"이다.
 *   한 사람이 이어서 실패한 것과 여럿이 실패한 것을 가르는 데 쓴다.
 *   checks는 값이 있는 칸의 수, misses는 값이 0인 칸의 수다. 1분마다 되는지 안 되는지 재는 지표에서 "10번 중 4번"을 센다. 긴 칸이 섞이면 minutes처럼 "모름"이다.
 *   last는 구간 안의 마지막 값이다. 하루 한 번 오는 값은 last와 긴 windowSec을 쓴다.
 * - usual: 이름 붙은 지표 값의 "평소"(A-10). 같은 시간대의 30분 값 최근 7개의 중앙값이다. 7일치가 안 되면 "배우는 중"이다.
 *   pick: 구간이 두 칸에 걸칠 때 큰 쪽(늘었는지 볼 때)과 작은 쪽(줄었는지 볼 때)
 * - shareBefore: 앞서 본 요청 가운데의 몫(둘째 지표에서 첫째 지표가 차지하는 비율). 읽은 끝에서 beforeSec보다 앞의 칸을, 둘째 지표가 atLeast건이 될 때까지 거꾸로 모은다.
 *   앱이 꺼져 있던 시간은 건너뛴다. "앞 24시간의 80%"로 적으면 밤마다 PC를 끄는 사람에게는 늘 "모름"이 된다. withinSec 안에서 못 채우면 "모름"이다. 첫째 지표를 그 시간의 80% 이상 읽지 못했어도 "모름"이다.
 * - divide: 뒤의 값이 0이면 null(없다는 것을 앎)이다. 모름이 섞이면 모름이다.
 * - least: 둘 가운데 작은 수. 한쪽이 null이면 다른 쪽이다.
 * - objects: "의도했어요"라고 답한 대상은 빼고 센다.
 * - coverage: 이 이유로 못 읽게 된 항목. 열린 문제는 끝날 때까지 그 항목들을 기억하고, 다시 읽었다는 증거가 있어야 읽은 것으로 센다. 마지막으로 실패한 뒤에 다시 물어서 성공한 것만 증거다.
 *   count는 아직 못 읽는 항목 수, ageSec은 가장 오래된 것이 못 읽게 된 뒤 지난 시간, readAgain은 다시 읽은 항목 수다. 읽지 못한 채 놓은 항목(연결을 끊음, 더는 읽지 않음, elsewhere)이 하나라도 있으면 readAgain은 0이다. 해당 없게 된 항목은 세지 않는다.
 *   elsewhere: 이 이유로 바뀐 항목은 다른 규칙이 말하므로 더 세지 않는다. 한 규칙의 coverage 값들은 이 목록들을 함께 쓴다.
 */
export type ValueDef =
  | {
    metric: string;
    agg: Aggregation;
    windowSec: number;
    offsetSec?: number;
    dims?: Record<string, string>;
    on?: TargetRef;
    minKnown?: number;
    split?: Split;
  }
  | { usual: string; pick?: UsualPick }
  | {
    shareBefore: [string, string];
    beforeSec: number;
    atLeast: number;
    withinSec: number;
    dims?: Record<string, string>;
    on?: TargetRef;
  }
  | { divide: [string, string] }
  | { multiply: [string, number] }
  | { least: [string, string] }
  | { fact: string; on?: TargetRef }
  | { event: EventKind; read: EventRead; withinSec: number; on?: TargetRef }
  | { objects: string; levels: ObjectLevel[]; on?: TargetRef }
  | {
    coverage: StatusReason[];
    read: CoverageRead;
    elsewhere?: StatusReason[];
  };

export type Condition = { all: Condition[] } | { any: Condition[] } | { not: Condition } | Compare;

/**
 * 값이 "모름"(아직 못 읽음)이면 결과도 "모름"이다(참·거짓·모름 세 값 논리).
 * 값이 null(없다는 것을 앎. 예: 최근 배포 없음)이면 크기 비교는 거짓이다.
 */
export interface Compare {
  value: string;
  gte?: number;
  gt?: number;
  lte?: number;
  lt?: number;
  eq?: Scalar | null;
  ne?: Scalar | null;
  in?: string[];
}

/** `MessageParam`의 종류 */
export type ParamType = "text" | "count" | "percent" | "times" | "ms" | "bytes" | "days" | "duration" | "time" | "message" | "node" | "term";

export type ParamValue = number | string;

/** "$이름"은 values에서 읽는다. "$self"는 규칙이 보고 있는 대상이다. */
export type ParamDef = { type: ParamType; value: ParamValue };

export interface MessageDef {
  /** "{group}"은 묶음 키로 바뀐다. 번역이 없으면 fallbackKey를 쓴다. */
  key: string;
  fallbackKey?: string;
  params?: Record<string, ParamDef>;
}

export type EvidenceCompareDef = { label: MessageDef; value: ParamDef };

export type EvidenceDef = { label: MessageDef; value: ParamDef; compare?: EvidenceCompareDef };

/** 감시 항목이나 점검의 ID. 한 규칙을 여러 노드가 함께 쓰면 노드 종류마다 적는다. */
export type RuleSource = SourceId | Partial<Record<TargetKind, SourceId>>;

export type Scope = { kinds: TargetKind[] };

export interface Level {
  severity: Severity;
  when: Condition;
  /** 이만큼 이어져야 알린다(A-3). */
  forSec: number;
}

export type QuestionDef = { mode: QuestionMode; prompt: MessageDef };

export interface NotifyDef {
  /** 이 심각도부터 알림을 보낸다. null이면 화면에만 보여 준다. */
  from: Severity | null;
  /** 이어지는 동안 다시 알리는 간격(초). null이면 다시 알리지 않는다. */
  repeatSec: number | null;
  recovered: boolean;
}

/** measured: 실제 응답으로 봄, documented: 문서로만 봄, assumed: 정하거나 짐작함 */
export type BasisLevel = "measured" | "documented" | "assumed";

export type Basis = { level: BasisLevel; note: string };

export interface Rule {
  id: string;
  source: RuleSource;
  nature: Nature;
  confidence: Confidence;
  /** 어떤 대상마다 한 번씩 평가하는지 */
  scope: Scope;
  /** 이 항목들을 읽을 수 있어야 판단한다. source가 감시 항목이면 그것도 필요한 것으로 본다. */
  requires: ItemId[];
  /** 읽지만, 못 읽어도 나머지로 판단할 수 있는 항목 */
  alsoReads?: ItemId[];
  /** 거짓이면 "해당 없음", 모르면 "확인 불가" */
  appliesWhen?: Condition;
  notApplicableReason?: StatusReason;
  values: Record<string, ValueDef>;
  /** 거짓이면 "판단 불가"(표본이 모자람) */
  minimum?: Condition;
  /** 위에서부터 보고 처음 맞는 단계를 쓴다. */
  levels: Level[];
  /** 평소값이 "배우는 중"인 7일 동안 levels 대신 쓰는 고정 기준(A-10). 없으면 그동안 판단하지 않는다. */
  learningLevels?: Level[];
  /**
   * 한 번 열린 뒤에는 이 조건이 참인 동안 이어진다고 본다. 없으면 levels를 그대로 쓴다.
   * 비교 구간이 문제 구간으로 밀려 들어와 저절로 풀리는 것과, 기준값 언저리에서 열렸다 닫히기를 되풀이하는 것을 막는다.
   */
  holdWhen?: Condition;
  /**
   * 닫을 때 이 조건이 참이어야 "끝났다"고 말한다(Finding.recovery). 거짓이거나 모르면 문제만 조용히 닫고 정상화 알림도 보내지 않는다.
   * 조건이 풀린 까닭이 "나아짐"이 아닐 수 있는 규칙에 쓴다. 예: 멈춤에서 복구 실패로 바뀜, 시간이 지나 기록이 빠짐
   */
  recoveredWhen?: Condition;
  /**
   * 요청을 세는 규칙에 쓴다. 조건이 풀린 뒤 성공한 요청을 3건 이상 봐야 닫는다. 그전에는 열어 둔다.
   * 요청이 끊긴 것을 나아진 것으로 읽지 않게 한다.
   */
  recoveredBySuccess?: boolean;
  /** 이 종류의 대상은 이 규칙이 "이상 없음"이라고 해야 "문제 없어요"를 붙일 수 있다. scope의 일부일 수 있고, 한 종류를 정하는 규칙은 하나뿐이다. */
  decides?: NodeKind[];
  /** 문제가 시작한 지 몇 초인지 알려 주는 값. 자료가 시작을 아는 규칙에만 있다(Finding.beganAt). */
  began?: string;
  /** "확인했어요"라고 답한 뒤 이 값이 답할 때의 두 배가 되거나, 실패율이 20%포인트 넘게 오르고 성공한 몫이 절반 아래로 줄면 더 나빠진 것으로 보고 다시 알린다. */
  worseBy?: string;
  /** 조건이 풀린 채 이만큼 지나면 "정상화됨"(A-4) */
  recoverSec: number;
  /** 이 규칙이 열려 있는 동안 같은 대상(또는 그 대상을 품은 묶음, 그 묶음 안의 대상)에서 따로 보여 주지 않을 규칙. 닫힌 뒤 30분까지 이어진다. */
  covers?: string[];
  /** object_group: 목록의 묶음(점검 이름)마다 문제 하나(A-13) */
  groupBy?: "object_group";
  title: MessageDef;
  /** 평소를 배우는 7일 동안 쓰는 제목. 평소값을 쓰는 제목(예: 배수)은 이때 만들 수 없다. 키는 .title_learning으로 끝난다. */
  learningTitle?: MessageDef;
  impact: MessageDef;
  evidence: EvidenceDef[];
  highlight: TargetRef[];
  docs: DocLink[];
  question?: QuestionDef;
  notify: NotifyDef;
  /** 기준값을 어디서 가져왔는지. 화면에는 보이지 않는다. */
  basis: Basis;
}

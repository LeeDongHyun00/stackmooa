//! 이름 목록 (registry/*.json). 수집 정의, 규칙, 화면이 함께 쓰는 이름을 한곳에 모은다.
//! 여기 없는 이름을 쓰면 형식 검사에서 걸린다.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::common::{CheckId, ItemId, StatusReason};
use super::rules::{BasisLevel, TargetKind};
use super::{SchemaVersion, literal};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Vocabulary {
    pub schema_version: SchemaVersion,
    pub metrics: Vec<MetricEntry>,
    pub facts: Vec<FactEntry>,
    pub object_sets: Vec<ObjectSetEntry>,
}

/// 이 값을 어디에 쓰는지. flow: 흐름도, card: 노드 카드, rule: 규칙
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Use {
    Flow,
    Card,
    Rule,
}

/// count: 칸 동안 센 값(더할 수 있다), gauge: 그 순간의 값(평균을 낸다)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MetricKind {
    Count,
    Gauge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    Bool,
    Ms,
    Days,
    Hours,
    Count,
    Bytes,
    Ratio,
}

literal!(EdgeTag, String, "edge", "\"edge\"");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(untagged)]
pub enum MetricTarget {
    Kind(TargetKind),
    Edge(EdgeTag),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MetricEntry {
    pub name: String,
    pub kind: MetricKind,
    pub unit: Unit,
    pub on: Vec<MetricTarget>,
    /// 값을 나누는 꼬리표의 이름
    pub dims: Vec<String>,
    /// 이 꼬리표가 붙은 값은 전체를 대표하지 않는다. 꼬리표를 묻지 않은 읽기에서는 뺀다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub splits: Option<Vec<String>>,
    pub uses: Vec<Use>,
    pub note: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FactType {
    String,
    Boolean,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FactEntry {
    pub name: String,
    pub r#type: FactType,
    pub on: Vec<TargetKind>,
    pub uses: Vec<Use>,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ObjectSetEntry {
    pub name: String,
    pub on: Vec<TargetKind>,
    pub uses: Vec<Use>,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Budgets {
    pub schema_version: SchemaVersion,
    pub note: String,
    pub budgets: Vec<Budget>,
}

/// 남은 시간을 알려 주는 방식. Supabase는 남은 초, Vercel은 유닉스 초다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ResetHeader {
    SecondsLeft,
    UnixSeconds,
    None,
}

/// 요청 한도를 함께 쓰는 묶음 하나
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Budget {
    pub name: String,
    /// 공급자의 한도. 모르면 null
    pub limit_per_min: Option<u32>,
    /// 앱이 스스로 지키는 상한
    #[schemars(range(min = 1))]
    pub cap_per_min: u32,
    pub reset_header: ResetHeader,
    pub scope: String,
    pub evidence: BasisLevel,
    /// 한 예산을 나눠 쓰는 몫(분당 횟수). 합은 capPerMin을 넘지 않는다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub shares: Option<BTreeMap<String, u32>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ScreenName {
    Flow,
    FindingCard,
    QuestionCard,
    NodeCard,
    Timeline,
    Coverage,
}

/// "이 앱이 아직 보지 않는 것". 문구는 `blind.<id>`다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BlindSpotEntry {
    pub id: String,
    /// 언제 보기 시작하는가
    pub until: String,
}

/// 화면마다의 설명. 여섯 화면이 모두 있어야 한다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScreenNotes {
    pub flow: String,
    pub finding_card: String,
    pub question_card: String,
    pub node_card: String,
    pub timeline: String,
    pub coverage: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ItemRegistry {
    pub schema_version: SchemaVersion,
    pub note: String,
    pub items: Vec<ItemEntry>,
    pub checks: Vec<CheckEntry>,
    pub blind_spots: Vec<BlindSpotEntry>,
    pub screens: ScreenNotes,
}

/// 규칙으로 볼 수 없어 앱으로 확인하는 P0 항목. stage는 PRD 10장의 단계다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OutsidePromises {
    pub stage: String,
    pub items: Vec<String>,
}

/// PRD의 P0 약속을 낱개로 나눈 것(registry/promises.json, 7-2)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PromiseRegistry {
    pub schema_version: SchemaVersion,
    pub note: String,
    pub promises: Vec<PromiseEntry>,
    pub outside: Vec<OutsidePromises>,
}

/// 아직 못 하는 약속. gap은 추적표의 번호다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EmptyPromise {
    pub gap: String,
    pub stage: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PromiseEntry {
    /// PRD의 항목 번호(예: IN-1, A-4)
    pub item: String,
    pub text: String,
    /// 이 약속을 지키는 규칙. 화면의 말에 관한 약속이면 비어 있다.
    pub rules: Vec<String>,
    /// 약속을 지키는지 보는 시험의 이름이나 앞 번호
    pub scenes: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub empty: Option<EmptyPromise>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ItemEntry {
    pub id: ItemId,
    /// 권한 점검(C-7)과 "확인 불가"를 기록하는 대상의 종류. 항목마다 하나다.
    pub coverage_on: TargetKind,
    /// 이 항목을 못 읽으면 "확인 불가"로 보여 줄 대상. 대상마다 대표 항목은 하나뿐이다.
    pub main_for: Vec<TargetKind>,
    /// 결과가 보이는 대상
    pub show_on: Vec<TargetKind>,
    pub screens: Vec<ScreenName>,
    /// "해당 없음"이 되는 이유
    pub not_applicable: Vec<StatusReason>,
    /// 노드 카드(H-3)에 보여 줄 지표, 사실, 목록의 이름
    pub card: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckEntry {
    pub id: CheckId,
    /// 판단에 쓰는 감시 항목
    pub items: Vec<ItemId>,
    pub screens: Vec<ScreenName>,
}

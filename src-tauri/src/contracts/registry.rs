//! 이름 목록 (registry/*.json). 수집 정의, 규칙, 화면이 함께 쓰는 이름을 한곳에 모은다.
//! 여기 없는 이름을 쓰면 형식 검사에서 걸린다.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::SchemaVersion;
use super::common::{CheckId, ItemId, StatusReason};
use super::ingest::{Caller, EdgeEvidence, EventKind, NodeKind, Provider};
use super::rules::{BasisLevel, TargetKind};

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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MetricEntry {
    pub name: String,
    pub kind: MetricKind,
    pub unit: Unit,
    pub on: Vec<TargetKind>,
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

/// 공급자가 한도를 세는 단위. route: 경로마다 따로. budget: 이 묶음의 요청을 모두 더해서
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LimitPer {
    Route,
    Budget,
}

/// 요청 한도를 함께 쓰는 묶음 하나
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Budget {
    pub name: String,
    /// 공급자의 한도. 모르면 null
    pub limit_per_min: Option<u32>,
    pub limit_per: LimitPer,
    /// 앱이 스스로 지키는 상한. limitPer가 route여도 묶음 전체를 더해서 센다. 그러면 어느 경로도 한도를 넘지 않는다.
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
    /// 켜면 이것을 보게 되는 규칙. 앱이 아직 켜지 않은 규칙은 모두 어느 줄엔가 있다.
    pub rules: Vec<String>,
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
    /// 이 수집을 모두 읽어야 항목을 읽은 것이다. 하나라도 못 읽으면 항목이 "확인 불가"다. 그 밖의 수집은 자기 값만 모르게 된다.
    pub read_by: Vec<String>,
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

// ── 곳과 길 (roads.json) ─────────────────────────────────

/// 어떤 곳이 흐름도에 있고, 어떤 길이 언제 생기고, 길의 숫자를 어디서 가져오는가. 모형 엔진과 문서와 Rust 엔진이 함께 읽는다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RoadRegistry {
    pub schema_version: SchemaVersion,
    /// 누가 불렀는지 알려 주는 수집. 이것을 읽지 못하는 동안만 쓰고 있는 곳에 짐작한 길을 둔다.
    pub calls_from: String,
    pub places: Vec<PlaceEntry>,
    pub callers: Vec<CallerEntry>,
    /// 이 순서대로 보낸다.
    pub roads: Vec<RoadEntry>,
    /// 그리지 않기로 한 길과 그 까닭
    pub not_drawn: Vec<NotDrawnEntry>,
    pub own_checks: Vec<OwnCheckEntry>,
}

/// always: 늘 있다. project: 프로젝트가 연결되어 있으면 있다. list: 공급자의 목록이나 배포가 정한다.
/// request: 어느 프로젝트에나 딸려 오므로 요청을 봐야 쓰는 곳이다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DecidedBy {
    Always,
    Project,
    List,
    Request,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlaceEntry {
    pub kind: NodeKind,
    /// 어느 공급자의 프로젝트 안에 있는가. 사용자는 null
    pub provider: Option<Provider>,
    pub decided_by: DecidedBy,
    /// 이 수집이 모두 온전히 읽고도 못 찾아야 "없다"고 한다. 그 밖의 수집은 있다는 것만 알려 줄 수 있다.
    pub collectors: Vec<String>,
    /// 온전히 읽은 지 이만큼 지나면 "없다"를 더는 믿지 않고 "알 수 없다"고 한다. null이면 시간으로는 바뀌지 않는다.
    pub absent_for_sec: Option<u32>,
    /// 이런 일이 있은 뒤에 다시 읽지 못했으면 "없다"를 더는 믿지 않는다. 배포에서 읽은 것은 다음 배포까지만 맞다.
    pub absent_until: Option<EventKind>,
    /// 이 수집이 온전히 읽히는 동안은 `absentUntil`의 일이 없었던 것을 안다. 그래서 `absentForSec`를 이것이 마지막으로 읽힌 때부터 센다.
    pub absent_while: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CallerEntry {
    pub caller: Caller,
    /// 이 요청이 떠난 곳. null이면 알 수 없어, 흐름도에 있는 함수 종류(functions, edge_functions)가 하나일 때만 그곳으로 짐작한다.
    pub place: Option<NodeKind>,
    /// 꼬리표를 알아보는 법. 수집 SQL이 같은 글자를 쓰는지 형식 검사가 본다.
    pub labels: Vec<String>,
}

/// always: 두 끝이 흐름도에 있으면 있다. called: 로그에서 그 요청을 봐야 있다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RoadWhen {
    Always,
    Called,
}

/// 길의 숫자를 어디서 가져오는가.
/// callers: 받는 곳의 값을 부른 쪽으로 나눈 것. to: 받는 곳의 합계. from: 보내는 곳의 합계(추정). functions: 함수의 합계(추정). none: 알 수 없음
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RoadSource {
    Callers,
    To,
    From,
    Functions,
    None,
}

/// counted: 숫자와 같은 곳에서 센다. some: 일부가 실패한다는 것만 안다. unknown: 모른다
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RoadFailures {
    Counted,
    Some,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RoadEntry {
    pub from: NodeKind,
    pub to: NodeKind,
    pub when: RoadWhen,
    /// 두 끝이 확실할 때의 값. 한쪽이라도 있는지 모르면 assumed다.
    pub evidence: EdgeEvidence,
    pub source: RoadSource,
    /// 숫자가 잰 것인가. false면 "추정"을 붙인다.
    pub measured: bool,
    pub failures: RoadFailures,
    pub has_time: bool,
    /// 한 번 열어 두고 오래 쓰는 길
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub lasting: Option<bool>,
    pub note: String,
}

/// details: 카드에서만 말한다. never: 있을 수 없는 길이라 말하지도 않는다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotDrawn {
    Details,
    Never,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NotDrawnEntry {
    pub from: NodeKind,
    pub to: NodeKind,
    pub told: NotDrawn,
    pub note: String,
}

/// 앱이 스스로 만드는 요청. 수집기가 요청 수에서 빼고, 뺀 수를 http.own_checks에 남긴다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnCheckEntry {
    /// 요청을 만드는 수집
    pub by: String,
    /// 그 요청이 섞이는 수집
    pub counted_in: String,
    pub place: NodeKind,
    /// 한 번 부를 때 섞이는 요청 수
    pub requests: u32,
}

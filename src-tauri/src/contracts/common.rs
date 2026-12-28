//! 기본 조각: 시각, 항목 ID, 대상 ID, 상태, 문장

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// 글자를 감싼 이름표 타입. 서로 다른 ID를 바꿔 넣으면 컴파일되지 않는다.
macro_rules! text_type {
    ($(#[doc = $doc:literal])* $name:ident, $pattern:literal) => {
        $(#[doc = $doc])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS, JsonSchema)]
        #[serde(transparent)]
        #[schemars(extend("pattern" = $pattern))]
        pub struct $name(pub String);
    };
}

text_type!(
    /// RFC 3339 시각. 항상 UTC(`Z`)로 적고, 화면에서만 현지 시각으로 바꾼다.
    IsoTime,
    r"^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\.[0-9]{3})?Z$"
);

// ── 감시 항목과 점검 ──────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS, JsonSchema)]
pub enum ItemId {
    #[serde(rename = "IN-1")]
    In1,
    #[serde(rename = "IN-2")]
    In2,
    #[serde(rename = "IN-3")]
    In3,
    #[serde(rename = "AP-4")]
    Ap4,
    #[serde(rename = "DB-5")]
    Db5,
    #[serde(rename = "DB-6")]
    Db6,
    #[serde(rename = "DB-7")]
    Db7,
    #[serde(rename = "SB-1")]
    Sb1,
    #[serde(rename = "SB-2")]
    Sb2,
    #[serde(rename = "SB-3")]
    Sb3,
    #[serde(rename = "SB-4")]
    Sb4,
    #[serde(rename = "SB-5")]
    Sb5,
    #[serde(rename = "SB-6")]
    Sb6,
    #[serde(rename = "SB-7")]
    Sb7,
    #[serde(rename = "SE-5")]
    Se5,
    #[serde(rename = "OP-1")]
    Op1,
    #[serde(rename = "OP-4")]
    Op4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS, JsonSchema)]
pub enum CheckId {
    #[serde(rename = "PC-5")]
    Pc5,
    #[serde(rename = "PC-7")]
    Pc7,
    #[serde(rename = "PC-10")]
    Pc10,
    #[serde(rename = "PC-14")]
    Pc14,
    #[serde(rename = "PC-15")]
    Pc15,
}

/// 감시 항목이 아닌 규칙: 감시가 끊김(A-6), Vercel 쪽 장애 가능성(A-11)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS, JsonSchema)]
pub enum SystemId {
    #[serde(rename = "A-6")]
    A6,
    #[serde(rename = "A-11")]
    A11,
}

// ── 대상 ─────────────────────────────────────────────────

text_type!(
    /// 노드. 예: data_api@r2
    NodeId,
    r"^[a-z_]+(@r[0-9]+)?$"
);
text_type!(
    /// 연결선. 예: client>data_api@r2
    EdgeId,
    r"^[a-z_]+(@r[0-9]+)?>[a-z_]+(@r[0-9]+)?$"
);
text_type!(
    /// 묶음. 예: supabase@r2
    GroupId,
    r"^(vercel|supabase)@r[0-9]+$"
);

/// 노드, 연결선, 묶음 가운데 하나. `@` 뒤의 r1, r2는 앱이 붙인 짧은 별명이다.
/// 공급자의 프로젝트 ID를 넣지 않아 알림이나 링크로 새지 않는다.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(transparent)]
#[ts(type = "NodeId | EdgeId | GroupId")]
pub struct TargetId(pub String);

impl JsonSchema for TargetId {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "TargetId".into()
    }
    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let parts = [generator.subschema_for::<NodeId>(), generator.subschema_for::<EdgeId>(), generator.subschema_for::<GroupId>()];
        schemars::json_schema!({
            "description": "노드, 연결선, 묶음 가운데 하나. @ 뒤의 r1, r2는 앱이 붙인 짧은 별명이다.",
            "anyOf": parts,
        })
    }
}

// ── 상태: 다섯 가지 축을 섞지 않는다 (02-data-format.md 4장) ─────

/// 이 항목을 감시할 수 있는가(C-7). 켜짐 / 준비 필요 / 지원 안 됨 / 해당 없음
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    On,
    NeedsSetup,
    Unsupported,
    NotApplicable,
}

/// 이번에 값을 읽었는가. 못 읽으면 "확인 불가"
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Reading {
    Ok,
    Unavailable,
}

/// 규칙이 내린 판단. 이상 없음 / 문제 있음 / 판단 불가 / 배우는 중 / 확인 불가 / 해당 없음
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Clear,
    Firing,
    Insufficient,
    Learning,
    Unavailable,
    NotApplicable,
}

/// 정보 / 주의 / 위험 (A-5)
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    Warning,
    Critical,
}

/// 확인됨 / 의심
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    Confirmed,
    Suspected,
}

/// 지금 벌어진 일(사고)인가, 미리 챙길 일(예방)인가. 홈의 "지금 괜찮아?" 답이 달라진다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Nature {
    Incident,
    Preventive,
}

/// "확인 불가"·"판단 불가"·"해당 없음"에는 반드시 이유가 붙는다.
/// no_new_data: 수집이 조용히 멈춰 새 값이 오지 않음(1-4).
/// requests_stopped: 요청이 갑자기 끊김. no_rule: 실패는 보이는데 판단할 규칙이 없음. rule_off: 사용자가 규칙을 끔.
/// no_domain: 확인할 도메인이 없음.
/// not_built: 이 버전에는 그것을 읽는 부분이 아직 없음. 기다려도 오지 않으므로 "모으고 있다"고 하지 않는다. capability는 unsupported다.
/// not_connected: 사용자가 연결을 끊었거나 아직 잇지 않음. 아무도 읽지 않으므로 "읽기 시작했다"거나 "다시 읽는다"고 하지 않는다.
/// site_blocks_probe: 로그인 벽이나 봇 차단에 막혀 사이트가 열리는지 알 수 없음(10-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum StatusReason {
    MissingPermission,
    TokenExpired,
    TokenInvalid,
    RateLimited,
    QuotaExceeded,
    ProviderError,
    Timeout,
    NetworkDown,
    FormatChanged,
    /// 공급자에게 닿기 전에 누군가(방화벽, 프록시)가 거절했다. 토큰과 공급자에 대해서는 아무것도 모른다.
    BlockedOnTheWay,
    AppWasOff,
    PcSleep,
    RetentionExpired,
    StreamGap,
    LogLineLimit,
    NoNewData,
    LowTraffic,
    WarmingUp,
    NoHistory,
    LearningBaseline,
    RequestsStopped,
    NoRule,
    RuleOff,
    SiteBlocksProbe,
    NoDomain,
    NoFunctions,
    NoEdgeFunctions,
    PlanNotFree,
    PlanFree,
    PlanUnknown,
    NoRecentDeploy,
    NotCheckedYet,
    NotConnected,
    NotBuilt,
}

// ── 문장 ─────────────────────────────────────────────────

/// 문장에 넣는 값.
/// text: 밖에서 온 글자(테이블 이름, 로그 조각). 화면은 이스케이프하고, 밖으로 보낼 때는 가린다.
/// percent: 0.042 → 4.2%. times: 2.4 → 2.4배. duration: 초 단위 길이.
/// message: 문장 속의 문장. 예: 알림을 닫았어요: "{title}". node: 화면에서 노드 이름으로 바꾼다.
/// term: 정해진 값의 이름. locales의 `term.<value>`로 바꾼다(예: timeout → 응답 없음).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(tag = "type", content = "value", rename_all = "snake_case", deny_unknown_fields)]
pub enum MessageParam {
    Text(String),
    Count(f64),
    Percent(f64),
    Times(f64),
    Ms(f64),
    Bytes(f64),
    Days(f64),
    Duration(f64),
    Time(IsoTime),
    Message(Box<Message>),
    Node(NodeId),
    Term(String),
}

/// 데이터에는 완성된 문장을 넣지 않는다. 번역 키와 값만 넣고, 화면과 알림이 locales/*.json으로 문장을 만든다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Message {
    /// locales/ko.json과 en.json에 모두 있어야 한다.
    #[schemars(extend("pattern" = r"^[a-z_]+(\.[A-Za-z0-9_-]+)+$"))]
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub params: Option<BTreeMap<String, MessageParam>>,
}

impl Message {
    pub fn new(key: &str) -> Self {
        Self { key: key.to_owned(), params: None }
    }
}

/// 이름표. 앱이 정한 이름은 번역 키로, 사용자의 이름(프로젝트 이름 등)은 글자로 넣는다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(untagged, deny_unknown_fields)]
pub enum Label {
    Key { key: String },
    Text { text: String },
}

/// "공식 문서 열기"가 여는 주소. 공급자의 문서와 상태 페이지, Postgres 문서만 쓴다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocLink {
    pub label_key: String,
    #[schemars(extend("pattern" = r"^https://(supabase\.com/docs|vercel\.com/docs|www\.postgresql\.org/docs|status\.supabase\.com|www\.vercel-status\.com)/"))]
    pub url: String,
}

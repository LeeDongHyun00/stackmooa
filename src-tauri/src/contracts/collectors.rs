//! 수집 정의 (collectors/*.json). 공급자가 바꿀 수 있는 것(경로, SQL, 필드 위치)만 파일에 둔다.
//! 호스트, 메서드, 인증 방법, 파서는 코드에 고정한다.

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::common::{ItemId, StatusReason};
use super::ingest::EventKind;
use super::rules::Basis;
use super::{SchemaVersion, literal};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CollectorFile {
    pub schema_version: SchemaVersion,
    pub collectors: Vec<Collector>,
}

/// 코드에 고정한 호스트의 이름. 파일에서 주소를 바꿀 수 없어 토큰이 다른 곳으로 가지 않는다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HostRef {
    SupabaseApi,
    VercelApi,
    SupabaseStatus,
    VercelStatus,
    OwnSite,
}

literal!(HttpTag, String, "http", "\"http\"");
literal!(LogsTag, String, "logs", "\"logs\"");
literal!(StreamTag, String, "stream", "\"stream\"");
literal!(ProbeTag, String, "probe", "\"probe\"");
literal!(ControlTag, String, "control", "\"control\"");
literal!(SupabaseApiHost, String, "supabase_api", "\"supabase_api\"");
literal!(VercelApiHost, String, "vercel_api", "\"vercel_api\"");
literal!(OwnSiteHost, String, "own_site", "\"own_site\"");
literal!(SupabaseStatusHost, String, "supabase_status", "\"supabase_status\"");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProbeKind {
    Http,
    Dns,
    ExposedFiles,
}

/// - logs: Supabase 로그 SQL. {step}은 칸 길이(초)로, 평소 60이고 소급 수집에서는 backfill.stepSec이다. 시간 범위는 요청의 인자로 보낸다.
/// - stream: NDJSON 스트림. 끊기면 바로 다시 연결한다.
/// - probe(own_site): 앱 PC에서 하는 외부 확인
/// - probe(supabase_status): 내 인터넷이 되는지 본다(A-11). 이미 쓰는 공개 상태 페이지로 확인한다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(untagged, rename_all_fields = "camelCase", deny_unknown_fields)]
pub enum CollectorRequest {
    Http {
        kind: HttpTag,
        host: HostRef,
        path: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        query: Option<BTreeMap<String, String>>,
    },
    Logs {
        kind: LogsTag,
        host: SupabaseApiHost,
        sql: String,
        max_span_sec: u32,
    },
    Stream {
        kind: StreamTag,
        host: VercelApiHost,
        path: String,
    },
    Probe {
        kind: ProbeTag,
        host: OwnSiteHost,
        probe: ProbeKind,
    },
    Control {
        kind: ProbeTag,
        host: SupabaseStatusHost,
        probe: ControlTag,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CollectorAuth {
    SupabaseToken,
    VercelToken,
    None,
}

/// first: 첫 화면을 그리는 데 필요, second: 첫 화면 뒤에 채움, demand: 필요할 때만
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    First,
    Second,
    Demand,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SoonerWhen {
    pub metric: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub dims: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Schedule {
    pub phase: Phase,
    /// 창이 보일 때의 간격(초). null이면 주기적으로 부르지 않는다.
    pub visible_sec: Option<u32>,
    /// 창이 숨겨졌을 때의 간격(초). null이면 주기적으로 부르지 않는다.
    pub hidden_sec: Option<u32>,
    /// 이 값이 새로 보이면 차례를 기다리지 않고 곧바로 한 번 읽는다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sooner_when: Option<SoonerWhen>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Outputs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub metrics: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub facts: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub events: Option<Vec<EventKind>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub objects: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub topology: Option<bool>,
}

/// 다시 켰을 때 메울 수 있는 기간(D-7)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BackfillDef {
    pub span_sec: u32,
    pub step_sec: u32,
    /// 한 번에 물어볼 길이. 응답 1,000행 한도에 걸리지 않게 나눈다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub chunk_sec: Option<u32>,
    /// 소급할 때만 바꾸는 쿼리 값
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub query: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BodyReason {
    pub status: String,
    pub field: String,
    pub reason: StatusReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Stability {
    Stable,
    Beta,
    Experimental,
    Undocumented,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Collector {
    pub id: String,
    pub items: Vec<ItemId>,
    /// 항목이 아니라 기능을 위한 수집(예: C-3 탐색, A-11 구분)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub features: Option<Vec<String>>,
    pub auth: CollectorAuth,
    /// 토큰을 만들 때 고르는 권한의 화면 이름
    pub permissions: Vec<String>,
    /// registry/budgets.json의 이름. 요청 한도를 함께 쓰는 묶음이다.
    pub budget: String,
    pub request: CollectorRequest,
    pub schedule: Schedule,
    /// 지표 한 칸의 길이(초). 없으면 60이다. 모름의 기준(10분과 칸 세 개 가운데 긴 것)이 이것을 따른다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub step_sec: Option<u32>,
    #[schemars(range(min = 1))]
    pub timeout_sec: u32,
    /// 한 번 읽을 때 많아야 몇 번 묻는가. 첫 번째도 센다. 1분에 물을 수 있는 횟수(budgets.json)보다 크지 않다.
    #[schemars(range(min = 1))]
    pub tries: u32,
    /// Rust 파서 이름. 파서가 읽는 필드의 위치는 fields에 둔다.
    pub parser: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub fields: Option<BTreeMap<String, String>>,
    pub outputs: Outputs,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub backfill: Option<BackfillDef>,
    /// HTTP 상태를 "확인 불가"의 이유로 바꾸는 표. 없는 코드는 provider_error다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub on_status: Option<BTreeMap<String, StatusReason>>,
    /// 같은 상태 코드라도 응답 본문의 칸이 참이면 이 이유를 쓴다. onStatus보다 먼저 본다(예: Vercel의 403과 invalidToken).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub on_body: Option<Vec<BodyReason>>,
    pub stability: Stability,
    /// 이 정의가 실제 응답으로 확인됐는지
    pub evidence: Basis,
}

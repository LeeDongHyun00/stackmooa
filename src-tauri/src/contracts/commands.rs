//! 명령 표. `ipc.ts`의 `Commands`와 `AppEvents`를 이 표로 만든다. 시험에서만 쓴다.
//!
//! 앞에 `global`이 붙은 명령은 서비스에 딸리지 않는다. 나머지는 인자에 serviceId나 FindingRef가 있어야 한다(10-2).
//! v0.1은 서비스를 하나만 보지만, 나중에 명령의 모양을 바꾸지 않으려고 미리 둔다. cross.ts가 검사한다.

use std::collections::BTreeMap;
use std::marker::PhantomData;

use ts_rs::{Config, TS};

use super::common::{EdgeId, IsoTime, ItemId, NodeId, TargetId};
use super::ingest::Provider;
use super::ipc::{
    AiChunk, AiPreview, AiProvider, AiRequest, AiSetup, AlertChannel, AppEvent, AppStart, BlindSpot, Connection, ConnectionChanged, ConnectionCheck,
    DemoAction, DemoState, DemoSummary, FindingRef, HomeUpdate, LogSample, RuleSwitch, ServiceCandidates, ServiceSettings, ServiceSettingsChange,
    ServiceSummary, Settings, SettingsChange, SignsOfLife, StillOpen, UpdateInfo, UpdateWithdrawn, WebhookKind,
};
use super::screen::{Answer, CoverageRow, Finding, TargetDetail, TimelineEntry, Trend};

/// @tauri-apps/api의 Channel. 계속 오는 자료에 쓴다.
pub struct Channel<T>(PhantomData<T>);

macro_rules! wrapper {
    ($name:ident) => {
        impl<T: TS> TS for $name<T> {
            type WithoutGenerics = Self;
            type OptionInnerType = Self;
            fn name(cfg: &Config) -> String {
                format!(concat!(stringify!($name), "<{}>"), T::name(cfg))
            }
            fn inline(cfg: &Config) -> String {
                Self::name(cfg)
            }
        }
    };
}
wrapper!(Channel);

pub struct CommandDef {
    pub name: &'static str,
    pub docs: Vec<&'static str>,
    pub global: bool,
    /// 인자의 앞부분으로 쓰는 타입(FindingRef)
    pub base: Option<String>,
    pub args: Vec<(&'static str, String)>,
    pub result: String,
    /// 표에 적은 Rust 타입 그대로. 실제 명령과 견준다(commands/contract.rs).
    pub rust_args: Vec<(&'static str, &'static str)>,
    pub rust_result: &'static str,
}

macro_rules! commands {
    (@global global) => { true };
    (@global) => { false };
    ($($(#[doc = $doc:literal])* $($global:ident)? : $name:ident $(($base:ty))? { $($arg:ident : $ty:ty),* } -> $result:ty;)*) => {
        pub fn commands(cfg: &Config) -> Vec<CommandDef> {
            vec![$(CommandDef {
                name: stringify!($name),
                docs: vec![$($doc.trim()),*],
                global: commands!(@global $($global)?),
                base: [$(<$base as TS>::name(cfg))?].into_iter().next(),
                args: vec![$((stringify!($arg), <$ty as TS>::name(cfg))),*],
                result: <$result as TS>::name(cfg),
                rust_args: vec![$((stringify!($arg), stringify!($ty))),*],
                rust_result: stringify!($result),
            }),*]
        }
    };
}

commands! {
    global: app_start {} -> AppStart;
    global: settings_set { change: SettingsChange } -> Settings;
    /// 창 안의 "닫아도 켜져 있어요"를 확인했다. 다시 보이지 않는다(D-1).
    global: still_open_seen {} -> ();

    global: update_check {} -> Option<UpdateInfo>;
    /// 받아 둔 업데이트를 설치하고 다시 켠다.
    /// 거절: 받아 둔 것이 없으면(거둬들여 버린 뒤에 눌렀을 때) not_found, 이미 설치하는 중이면 invalid_input.
    global: update_install {} -> ();

    /// 비밀 값(token, webhookUrl, key)을 받는 명령은 실패해도 그 값을 AppError에 되돌려 담지 않는다.
    /// 공급자가 토큰을 받지 않은 것은 실패가 아니라 ok가 거짓인 답이다. 공급자의 답을 듣지 못했으면 실패다:
    /// 인터넷이 끊겼으면 network_down, 한도에 걸렸으면 rate_limited, 그 밖에는 read_failed.
    /// 보내기 전에 거절: service_role·secret 키와 키가 아닌 글자는 invalid_input, 다른 공급자의 토큰은 wrong_provider.
    global: connection_check { provider: Provider, token: String } -> ConnectionCheck;
    /// expiresAt은 공급자가 알려 주지 않을 때 사용자가 고른 만료일이다. 공급자가 알려 준 것이 있으면 쓰지 않는다.
    /// 아무 프로젝트도 보지 않는 같은 공급자의 연결은 새것으로 바뀐다. 보고 있으면 invalid_input이다. connection_replace를 쓴다.
    /// 연결을 지운 서비스의 프로젝트가 새 목록에 있으면 앞의 기록에 이어진다.
    global: connection_save { checkId: String, expiresAt: Option<IsoTime> } -> Connection;
    /// 기록, 설정, "의도했어요" 답을 그대로 두고 토큰만 바꾼다(2-3). 새 토큰을 저장한 뒤 옛 토큰을 지운다.
    /// 거절: 공급자가 다르면 wrong_provider, 지금 보는 프로젝트가 새 토큰의 목록에 없으면 project_not_visible,
    /// 확인한 지 10분이 지났으면 expired, 토큰이 틀렸으면 provider_refused. 거절하면 옛 토큰을 그대로 쓴다.
    global: connection_replace { connectionId: String, checkId: String, expiresAt: Option<IsoTime> } -> Connection;
    global: connection_list {} -> Vec<Connection>;
    /// 토큰을 보안 저장소에서 먼저 지우고 행을 지운다. 서비스와 기록은 남는다.
    global: connection_remove { connectionId: String } -> ();
    /// 저장한 연결들의 프로젝트. 앱을 다시 켠 뒤에는 공급자에게 다시 묻는다.
    /// 한 공급자만 답하지 않으면 다른 쪽은 그대로 주고, 답하지 않은 쪽을 incomplete에 적는다. 모두 답하지 않으면 실패다.
    global: service_candidates {} -> ServiceCandidates;
    /// vercel과 supabase는 choiceId다. 적어도 하나는 있어야 한다. 서비스가 이미 있으면 invalid_input(connect.one_service)이다.
    global: service_create { name: String, vercel: Option<String>, supabase: Option<String> } -> ServiceSummary;
    /// 이미 있는 서비스에 나머지 공급자의 프로젝트를 더한다. 그 공급자의 프로젝트를 이미 보고 있으면 invalid_input이다.
    : service_add { serviceId: String, choiceId: String } -> ServiceSummary;
    /// 서비스의 연결(토큰부터)과 기록을 모두 지운다. 되돌릴 수 없다. 화면이 무엇이 없어지는지 묻고 난 뒤에만 부른다.
    : service_remove { serviceId: String } -> ();
    : service_settings_get { serviceId: String } -> ServiceSettings;
    : service_settings_set { serviceId: String, change: ServiceSettingsChange } -> ServiceSettings;
    /// registry/items.json의 항목마다 한 줄. 아직 읽지 않은 항목은 reading이 unavailable, reason이 not_checked_yet이다.
    /// 연결하지 않은 공급자의 항목은 나오지 않는다.
    : coverage_list { serviceId: String } -> Vec<CoverageRow>;
    /// 이 항목들에 필요한 권한을 지금 다시 물어본다. 값은 읽지 않으므로 "켜짐"으로 바꾸지 않는다.
    /// 공급자가 토큰을 더 받지 않으면 provider_refused이고 연결은 invalid가 된다.
    : coverage_recheck { serviceId: String, itemIds: Vec<ItemId> } -> Vec<CoverageRow>;

    /// 부르면 저장된 마지막 화면을 바로 보내고, 바뀔 때마다 전체를 다시 보낸다(1초에 한 번까지).
    : home_subscribe { serviceId: String, updates: Channel<HomeUpdate> } -> ();
    /// What people did today: saves by table, sign-ins, new accounts, uploads. null if no Supabase project is connected.
    /// Names of tables stay on this PC: to an AI they go only after the preview.
    : life_today { serviceId: String } -> Option<SignsOfLife>;
    : target_detail { serviceId: String, target: TargetId } -> TargetDetail;
    /// dims를 주면 그 꼬리표의 값만(예: 경로 하나) 돌려준다.
    : trend { serviceId: String, metric: String, target: TargetId, dims: Option<BTreeMap<String, String>>, spanSec: u32 } -> Trend;
    : timeline_list { serviceId: String, before: Option<IsoTime>, limit: u32 } -> Vec<TimelineEntry>;
    : off_gap_seen { serviceId: String } -> ();
    : node_move { serviceId: String, node: NodeId, x: f64, y: f64 } -> ();
    : edge_set { serviceId: String, from: NodeId, to: NodeId, hidden: bool } -> EdgeId;

    : finding_get (FindingRef) {} -> Finding;
    /// "확인했어요"(A-17). 다시 알리지 않고, 1시간 안에 다시 열린 같은 문제에도 이어진다. 답할 때의 실패율이 10%보다 낮았으면 그 뒤에도 이어진다.
    /// 등급이 오르거나 규칙의 worseBy 값이 답할 때의 두 배가 되거나, 실패율이 20%포인트 넘게 오르고 성공한 몫이 절반 아래로 줄면 저절로 풀리고 다시 알린다.
    /// 지금 벌어진 일만 받는다. 미리 챙길 일은 finding_fold를 쓴다. 감시가 끊긴 것(A-6)은 invalid_input이다.
    : finding_acknowledge (FindingRef) { acknowledged: bool } -> Finding;
    /// 연결 화면은 서비스를 만들기 전에 이 목록을 보인다.
    global: blind_spot_list {} -> Vec<BlindSpot>;
    : rule_list { serviceId: String } -> Vec<RuleSwitch>;
    /// 끈 규칙은 돌지 않는다. 그 규칙이 보던 노드에는 "문제 없어요"를 붙이지 않고, "보지 않는 것" 목록에 넣는다. A-6 규칙은 invalid_input이다.
    : rule_switch { serviceId: String, ruleId: String, off: bool } -> RuleSwitch;
    /// 미리 챙길 일을 접어 두거나 다시 꺼낸다(A-15). 등급이 오르면 저절로 다시 나온다.
    /// 지금 벌어진 일, 위험, 의도를 묻는 문제(intent_answer를 쓴다)는 접을 수 없다. 그때는 invalid_input을 돌려준다.
    : finding_fold (FindingRef) { folded: bool } -> Finding;
    /// answer가 null이면 답을 되돌린다. ERROR 등급은 subjectKeys가 하나일 때만 받는다(A-14).
    : intent_answer (FindingRef) { subjectKeys: Vec<String>, answer: Option<Answer> } -> Finding;
    : log_samples (FindingRef) {} -> Vec<LogSample>;

    global: alert_channel_list {} -> Vec<AlertChannel>;
    /// 웹훅 주소는 정해진 호스트와 경로 모양만 받는다(05-security.md 6장).
    global: alert_channel_save { kind: WebhookKind, webhookUrl: String } -> AlertChannel;
    global: alert_channel_toggle { channelId: String, enabled: bool } -> AlertChannel;
    /// 시험 알림을 보낸다. 데모에서는 not_allowed_in_demo
    global: alert_channel_test { channelId: String } -> AlertChannel;
    global: alert_channel_remove { channelId: String } -> ();

    global: ai_setup_list {} -> Vec<AiSetup>;
    /// baseUrl을 처음 넣거나 바꾸면 Rust가 운영체제 확인 창을 띄운 뒤에만 저장한다.
    global: ai_setup_save { provider: AiProvider, key: String, model: String, baseUrl: Option<String> } -> AiSetup;
    global: ai_setup_remove { provider: AiProvider } -> ();
    /// 로그는 사용자가 고른 줄만 넣는다(L-7). question도 가리기를 거친다.
    : ai_preview (FindingRef) { question: Option<String>, logSampleIds: Vec<u32> } -> AiPreview;
    /// 미리보기에서 본 글만 보낼 수 있다. 데모에서는 not_allowed_in_demo
    global: ai_ask { previewId: String, provider: AiProvider, answer: Channel<AiChunk> } -> AiRequest;
    global: ai_cancel { requestId: String } -> ();

    global: demo_list {} -> Vec<DemoSummary>;
    global: demo_start { scenarioId: String, recording: bool } -> DemoState;
    global: demo_control { action: DemoAction } -> DemoState;
    global: demo_stop {} -> ();

    /// 허용 목록(공식 문서, 공급자 대시보드)에 있는 주소만 기본 브라우저로 연다.
    global: link_open { url: String } -> ();
}

/// Rust에서 화면으로 가는 이벤트. 작고 드문 것만 보낸다. (이름, 설명, 내용의 타입)
pub fn events(cfg: &Config) -> Vec<(&'static str, &'static str, String)> {
    fn event<E: AppEvent>(cfg: &Config, docs: &'static str) -> (&'static str, &'static str, String) {
        (E::NAME, docs, E::name(cfg))
    }
    vec![
        event::<FindingRef>(cfg, "알림이나 stackmooa:// 링크로 열었을 때"),
        event::<UpdateInfo>(cfg, "업데이트를 받아 두었을 때"),
        event::<UpdateWithdrawn>(cfg, "받아 둔 업데이트를 버렸을 때"),
        event::<StillOpen>(cfg, "창을 처음 닫았을 때(D-1)"),
        event::<ConnectionChanged>(cfg, ""),
        event::<DemoState>(cfg, ""),
    ]
}

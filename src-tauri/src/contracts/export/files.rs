//! 어떤 타입을 어떤 파일에 넣는지 정하고, 파일의 글을 만든다.

use std::collections::BTreeMap;

use schemars::generate::SchemaSettings;
use schemars::{JsonSchema, SchemaGenerator};
use serde_json::{Map, Value, json};
use ts_rs::{Config, TS};

use super::typescript::{declaration, doc_comment, doc_lines, mentions};
use super::{Generated, json::normalize};
use crate::contracts::commands::{CommandDef, commands, events};
use crate::contracts::{collectors, common, demo, ingest, ipc, life, registry, rules, screen};

struct TypeEntry {
    name: String,
    decl: String,
    docs: Option<String>,
    list: Option<&'static str>,
    /// 스키마를 만드는 함수. ipc의 타입은 파일에 저장하지 않아 스키마가 없다.
    schema: Option<fn(&mut SchemaGenerator) -> schemars::Schema>,
}

struct Module {
    file: &'static str,
    about: &'static str,
    types: Vec<TypeEntry>,
}

fn entry<T: TS + ?Sized>(cfg: &Config, list: Option<&'static str>, schema: Option<fn(&mut SchemaGenerator) -> schemars::Schema>) -> TypeEntry {
    TypeEntry { name: T::name(cfg), decl: T::decl(cfg), docs: T::docs(), list, schema }
}

fn schema_of<T: JsonSchema>(generator: &mut SchemaGenerator) -> schemars::Schema {
    generator.subschema_for::<T>()
}

macro_rules! types {
    (@list $list:literal) => { Some($list) };
    (@list) => { None };
    ($cfg:ident, $module:ident: $($name:ident $(= $list:literal)?),* $(,)?) => {
        vec![$(entry::<$module::$name>($cfg, types!(@list $($list)?), Some(schema_of::<$module::$name>))),*]
    };
    ($cfg:ident, no_schema $module:ident: $($name:ident $(= $list:literal)?),* $(,)?) => {
        vec![$(entry::<$module::$name>($cfg, types!(@list $($list)?), None)),*]
    };
}

fn data_modules(cfg: &Config) -> Vec<Module> {
    vec![
        Module {
            file: "common",
            about: "기본 조각",
            types: types!(cfg, common:
                IsoTime, ItemId = "ITEM_IDS", CheckId = "CHECK_IDS", SystemId, NodeId, EdgeId, GroupId, TargetId,
                Capability = "CAPABILITIES", Reading = "READINGS", Verdict = "VERDICTS", Severity = "SEVERITIES", Confidence = "CONFIDENCES",
                Nature = "NATURES", StatusReason = "STATUS_REASONS", MessageParam, Message, Label, DocLink),
        },
        Module {
            file: "ingest",
            about: "수집기가 내보내는 것. 실제 수집기와 데모 수집기는 모두 IngestBatch만 내보낸다.",
            types: types!(cfg, ingest:
                SourceKind, IngestSource, IngestBatch, IngestItem, NodeKind = "NODE_KINDS", Provider, FlowGroup, Presence, FlowNode, EdgeEvidence,
                FlowEdge, Caller = "CALLERS", SeenPlace, SeenCall, SeenGroup, TopologyUpdate, Quality, MetricSeries, EventKind = "EVENT_KINDS", MonitorEvent, Scalar, FactUpdate, ObjectLevel,
                InventoryObject, ObjectSet, CoverageUpdate),
        },
        Module {
            file: "screen",
            about: "화면이 받는 것. 화면은 이 형식만 알고, 공급자 API의 모양은 모른다.",
            types: types!(cfg, screen:
                Counts, EvidenceCompare, Evidence, Answer = "ANSWERS", QuestionSubject, QuestionMode, IntentQuestion, FindingStatus, Finding, FlowBasis, RoadProblem,
                EdgeFlow, Health = "HEALTHS", TargetState, Tone = "TONES", HeadlineLink, Headline, FindingEventKind, TimelineKind, TimelineEntry,
                Backfill, OffGap, ChannelKind, BrokenChannel, CoverageCounts, MonitorStatus, ProviderCheck, PlaceHour, CountedHour, UnreadPlace, Glance, HomeSnapshot, Trend, CoverageRow, CardFact, CardGroup,
                CardList, TargetDetail),
        },
        Module {
            file: "life",
            about: "What people did with the service today",
            types: types!(cfg, life: LifeKind, LifeStep, LifeAct, SavesToday, LifeTable, SignsOfLife),
        },
        Module {
            file: "rules",
            about: "알림·점검 규칙(rules/*.json). 03-rules.md가 읽는 순서를 설명한다.",
            types: types!(cfg, rules:
                RuleFile, SourceId, GroupKind, TargetKind, TargetRef, Aggregation = "AGGREGATIONS", SplitSide, Split, UsualPick, EventRead,
                CoverageRead, ValueDef, Condition, Compare, ParamType, ParamValue, ParamDef, MessageDef, EvidenceCompareDef, EvidenceDef, RuleSource,
                Scope, Level, QuestionDef, NotifyDef, BasisLevel, Basis, Rule),
        },
        Module {
            file: "collectors",
            about: "수집 정의(collectors/*.json). 호스트, 메서드, 인증 방법, 파서는 코드에 고정한다.",
            types: types!(cfg, collectors:
                CollectorFile, HostRef = "HOST_REFS", ProbeKind, CollectorRequest, CollectorAuth, Phase, SoonerWhen, Schedule, Outputs, BackfillDef,
                BodyReason, Stability, Collector),
        },
        Module {
            file: "registry",
            about: "이름 목록(registry/*.json). 수집 정의, 규칙, 화면이 함께 쓰는 이름을 한곳에 모은다.",
            types: types!(cfg, registry:
                Vocabulary, Use, MetricKind, Unit, MetricEntry, FactType, FactEntry, ObjectSetEntry, Budgets, ResetHeader, LimitPer, Budget,
                ScreenName = "SCREENS", BlindSpotEntry, ScreenNotes, ItemRegistry, OutsidePromises, PromiseRegistry, EmptyPromise, PromiseEntry,
                ItemEntry, CheckEntry, RoadRegistry, DecidedBy, PlaceEntry, CallerEntry, RoadWhen, RoadSource, RoadFailures, RoadEntry, NotDrawn,
                NotDrawnEntry, OwnCheckEntry),
        },
        Module {
            file: "demo",
            about: "데모 시나리오(demo/*.json). expected는 규칙 엔진이 내야 할 답이다.",
            types: types!(cfg, demo: RecordingSize, DemoScenario, DemoTouched, DemoDetail, DemoExpected, DemoStep),
        },
    ]
}

fn ipc_module(cfg: &Config) -> Module {
    Module {
        file: "ipc",
        about: "화면과 Rust 사이의 명령과 이벤트. 화면은 여기 있는 명령만 부를 수 있다(05-security.md 5장).",
        types: types!(cfg, no_schema ipc:
            ErrorCode = "ERROR_CODES", AppError, Locale, Theme, Motion, Settings, SettingsChange, ServiceSettings, ServiceSettingsChange, Platform, OpenScreen,
            AppStart,            ProjectChoice, ConnectionCheck, ConnectionStatus, ExpirySource, Connection, SuggestionWhy, ServiceSuggestion, ServiceCandidates,
            ServiceSummary, RuleSwitch, BlindSpot, FindingRef, WebhookKind, AlertChannel, AiProvider = "AI_PROVIDERS", AiSetup, MaskKind, MaskCount,
            AiPreview, AiChunk, AiRequest, LogSample, UpdateInfo, UpdateWithdrawn, StillOpen, HomeUpdate, DemoSummary, DemoState, DemoAction, ConnectionChanged),
    }
}

fn header(module: &Module) -> String {
    format!(
        "// StackMooa 공통 데이터 형식 v1 · {}\n// src-tauri/src/contracts/{}.rs에서 만든 파일. 직접 고치지 않는다. 다시 만들기: npm run contracts\n",
        module.about, module.file
    )
}

fn imports(module: &Module, body: &str, all: &[&Module]) -> String {
    let lines: String = all
        .iter()
        .filter(|other| other.file != module.file)
        .filter_map(|other| {
            let names: Vec<&str> = other.types.iter().map(|item| item.name.as_str()).filter(|name| mentions(body, name)).collect();
            (!names.is_empty()).then(|| format!("import type {{ {} }} from \"./{}.ts\";\n", names.join(", "), other.file))
        })
        .collect();
    if lines.is_empty() { lines } else { format!("\n{lines}") }
}

fn args_text(command: &CommandDef) -> String {
    let fields = command.args.iter().map(|(name, ty)| format!("{name}: {}", super::typescript::pretty(ty, "  "))).collect::<Vec<_>>().join("; ");
    match (&command.base, fields.as_str()) {
        (Some(base), "") => base.clone(),
        (Some(base), fields) => format!("{base} & {{ {fields} }}"),
        (None, "") => "None".to_owned(),
        (None, fields) => format!("{{ {fields} }}"),
    }
}

fn command_text(command: &CommandDef) -> String {
    let docs: Vec<String> = command.docs.iter().map(|line| (*line).to_owned()).collect();
    let result = super::typescript::pretty(&command.result, "  ");
    format!("{}  {}: Command<{}, {result}>;\n", doc_comment(&docs, "  "), command.name, args_text(command))
}

fn call_section(cfg: &Config) -> String {
    let all = commands(cfg);
    let global: Vec<String> = all.iter().filter(|command| command.global).map(|command| format!("\"{}\"", command.name)).collect();
    let rows: String = global.chunks(6).map(|row| format!("  {},\n", row.join(", "))).collect();
    let body: String = all.iter().map(command_text).collect();
    let events: String = events(cfg)
        .iter()
        .map(|(name, docs, ty)| {
            let docs: Vec<String> = docs.lines().map(str::to_owned).collect();
            format!("{}  \"{name}\": {ty};\n", doc_comment(&docs, "  "))
        })
        .collect();
    format!(
        r#"
/** @tauri-apps/api의 Channel. 스냅샷과 AI 답변처럼 계속 오는 자료에 쓴다. */
export interface Channel<T> {{
  onmessage: (message: T) => void;
}}

type None = Record<string, never>;

/** 서비스에 딸리지 않은 명령. 여기 없는 명령은 args에 serviceId나 FindingRef가 있어야 한다(10-2). cross.ts가 검사한다. */
export const GLOBAL_COMMANDS = [
{rows}] as const;

interface Command<Args, Result> {{
  args: Args;
  result: Result;
}}

export interface Commands {{
{body}}}

/** 화면 코드가 쓰는 유일한 호출 함수. invoke를 직접 부르지 않는다. */
export type Call = <Name extends keyof Commands>(
  name: Name,
  args: Commands[Name]["args"],
) => Promise<Commands[Name]["result"]>;

/** Rust가 화면으로 보내는 이벤트. 작고 드문 것만 */
export interface AppEvents {{
{events}}}
"#
    )
}

fn typescript_file(module: &Module, extra: &str, all: &[&Module]) -> Generated {
    let types: String = module.types.iter().map(|item| format!("\n{}", declaration(&item.decl, item.docs.as_deref(), item.list))).collect();
    let constants = match module.file {
        "common" => "\nexport const SCHEMA_VERSION = 1;\n".to_owned(),
        "demo" => format!("\n/** 데모의 서비스. 명령의 serviceId에 이것을 넣는다. */\nexport const DEMO_SERVICE_ID = \"{}\";\n", demo::DEMO_SERVICE_ID),
        _ => String::new(),
    };
    let body = format!("{types}{extra}");
    Generated { path: format!("{}.ts", module.file), text: format!("{}{}{constants}{body}", header(module), imports(module, &body, all)) }
}

fn schema_files(modules: &[Module]) -> Vec<Generated> {
    let mut generator = SchemaSettings::draft2020_12().for_serialize().into_generator();
    for make in modules.iter().flat_map(|module| &module.types).filter_map(|item| item.schema) {
        make(&mut generator);
    }
    let files: BTreeMap<String, &str> = modules.iter().flat_map(|module| module.types.iter().map(|item| (item.name.clone(), module.file))).collect();
    let made = generator.definitions();
    modules
        .iter()
        .map(|module| {
            let defs: Map<String, Value> = module
                .types
                .iter()
                .map(|item| {
                    let raw = made.get(&item.name).unwrap_or_else(|| panic!("스키마가 없는 타입 {}", item.name));
                    (item.name.clone(), described(normalize(raw, module.file, &files), item))
                })
                .collect();
            let file = json!({
                "$schema": "https://json-schema.org/draft/2020-12/schema",
                "$id": format!("{}.schema.json", module.file),
                "$comment": format!("src-tauri/src/contracts/{}.rs에서 만든 파일. 직접 고치지 않는다.", module.file),
                "$defs": defs,
            });
            let text = serde_json::to_string_pretty(&file).unwrap_or_else(|error| panic!("{error}"));
            Generated { path: format!("schema/{}.schema.json", module.file), text: text + "\n" }
        })
        .collect()
}

fn described(schema: Value, item: &TypeEntry) -> Value {
    let (Value::Object(mut object), Some(docs)) = (schema.clone(), &item.docs) else { return schema };
    object.entry("description").or_insert_with(|| json!(doc_lines(docs).join(" ")));
    Value::Object(object)
}

/// `docs/stage1/contracts`에 있어야 하는 파일 전부
pub fn generate() -> Vec<Generated> {
    let cfg = Config::new().with_large_int("number");
    let data = data_modules(&cfg);
    let ipc = ipc_module(&cfg);
    let all: Vec<&Module> = data.iter().chain([&ipc]).collect();
    let typescript = all.iter().map(|module| {
        let extra = if module.file == "ipc" { call_section(&cfg) } else { String::new() };
        typescript_file(module, &extra, &all)
    });
    typescript.chain(schema_files(&data)).collect()
}

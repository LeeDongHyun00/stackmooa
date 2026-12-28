//! 실제 명령이 계약의 표와 같은지 소스를 읽어 견준다.
//!
//! 명령의 이름, 인자의 이름과 타입, 결과의 타입 가운데 하나만 달라도 떨어진다. 이벤트는 견줄 것이 없다.
//! `events::send`가 내용의 타입에서 이름을 얻고, 다른 길로 보내는 것은 clippy가 막는다.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use quote::ToTokens;
use syn::{FnArg, GenericArgument, Item, ItemFn, Pat, PathArguments, ReturnType, Type, UseTree};

use crate::COMMAND_NAMES;
use crate::contracts::commands::commands;

const APP: &str = include_str!("../app.rs");
const TABLE: &str = include_str!("../contracts/commands.rs");
const IPC: &str = include_str!("../contracts/ipc.rs");
/// Tauri가 채워 주는 인자. 화면은 보내지 않는다.
const INJECTED: [&str; 5] = ["AppHandle", "State", "Window", "Webview", "WebviewWindow"];
const PLAIN: [&str; 10] = ["Option", "Vec", "String", "BTreeMap", "bool", "u32", "i64", "f64", "str", "Channel"];

/// 파일 이름과 내용
type Sources = BTreeMap<String, String>;

#[derive(Debug, PartialEq)]
struct Shape {
    args: BTreeMap<String, String>,
    result: String,
}

/// 타입의 이름이 어느 모듈에서 왔는지까지 적는다. 이름만 같은 다른 타입을 알아본다.
type Imports = BTreeMap<String, String>;

/// 이 폴더의 명령 파일을 모두 읽는다. 파일을 더해도 빠뜨리지 않는다.
fn sources() -> Sources {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/commands");
    let files = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path());
    let read = |path: PathBuf| (path.file_name().unwrap().to_str().unwrap().to_owned(), std::fs::read_to_string(&path).unwrap().replace("\r\n", "\n"));
    files.map(read).filter(|(name, _)| name != "contract.rs").collect()
}

fn functions(source: &str) -> Vec<ItemFn> {
    let is_command = |one: &ItemFn| one.attrs.iter().any(|attr| attr.path().to_token_stream().to_string() == "tauri :: command");
    let items = syn::parse_file(source).unwrap().items;
    items.into_iter().filter_map(|item| if let Item::Fn(one) = item { Some(one) } else { None }).filter(is_command).collect()
}

fn imports(source: &str) -> Imports {
    fn walk(tree: &UseTree, path: &str, found: &mut Imports) {
        match tree {
            UseTree::Path(step) => walk(&step.tree, &format!("{path}{}::", step.ident), found),
            UseTree::Group(group) => group.items.iter().for_each(|one| walk(one, path, found)),
            UseTree::Name(name) => {
                found.insert(name.ident.to_string(), format!("{path}{}", name.ident));
            }
            UseTree::Rename(renamed) => {
                found.insert(renamed.rename.to_string(), format!("{path}{}", renamed.ident));
            }
            UseTree::Glob(_) => {}
        }
    }
    let mut found = Imports::new();
    for item in syn::parse_file(source).unwrap().items {
        if let Item::Use(one) = item {
            walk(&one.tree, "", &mut found);
        }
    }
    found.into_iter().map(|(name, path)| (name, path.replacen("super::", "crate::contracts::", 1))).collect()
}

fn full_name(ty: &Type, imports: &Imports) -> String {
    let text = ty.to_token_stream().to_string();
    let words = text.split(' ').map(|word| {
        let is_name = word.starts_with(|letter: char| letter.is_ascii_alphabetic());
        if !is_name || PLAIN.contains(&word) {
            return word.to_owned();
        }
        imports.get(word).unwrap_or_else(|| panic!("{word}가 어디서 왔는지 모른다. use로 들여온다")).clone()
    });
    words.collect::<Vec<_>>().join(" ")
}

fn camel(name: &str) -> String {
    let mut words = name.split('_');
    let first = words.next().unwrap_or_default().to_owned();
    words.fold(first, |done, word| done + &word[..1].to_uppercase() + &word[1..])
}

fn last_name(ty: &Type) -> String {
    let Type::Path(path) = ty else { return String::new() };
    path.path.segments.last().unwrap().ident.to_string()
}

/// `Result<T, AppError>`의 T. 다른 모양으로 실패하는 명령은 받지 않는다.
fn success(command: &ItemFn) -> Type {
    let ReturnType::Type(_, ty) = &command.sig.output else { panic!("{}: Result를 돌려주지 않는다", command.sig.ident) };
    let Type::Path(path) = &**ty else { panic!("{}: Result가 아니다", command.sig.ident) };
    let last = path.path.segments.last().unwrap();
    let PathArguments::AngleBracketed(inside) = &last.arguments else { panic!("{}: Result가 아니다", command.sig.ident) };
    let types: Vec<&Type> = inside.args.iter().filter_map(|one| if let GenericArgument::Type(ty) = one { Some(ty) } else { None }).collect();
    assert_eq!((last.ident.to_string().as_str(), types.len()), ("Result", 2), "{}", command.sig.ident);
    assert_eq!(last_name(types[1]), "AppError", "{}", command.sig.ident);
    types[0].clone()
}

fn real(sources: &Sources) -> BTreeMap<String, Shape> {
    let mut all = BTreeMap::new();
    for (file, source) in sources {
        for (name, shape) in shapes(source) {
            assert!(all.insert(name.clone(), shape).is_none(), "{file}: {name}이(가) 두 파일에 있다");
        }
    }
    all
}

fn shapes(source: &str) -> BTreeMap<String, Shape> {
    let imports = imports(source);
    let shape = |command: &ItemFn| {
        let args = command.sig.inputs.iter().filter_map(|arg| {
            let FnArg::Typed(arg) = arg else { panic!("self를 받는 명령은 없다") };
            let Pat::Ident(name) = &*arg.pat else { panic!("{}: 인자는 이름 하나로 받는다", command.sig.ident) };
            let is_injected = INJECTED.contains(&last_name(&arg.ty).as_str());
            (!is_injected).then(|| (camel(&name.ident.to_string()), full_name(&arg.ty, &imports)))
        });
        Shape { args: args.collect(), result: full_name(&success(command), &imports) }
    };
    let found = functions(source);
    for command in &found {
        let is_bare =
            command.attrs.iter().all(|attr| matches!(attr.meta, syn::Meta::Path(_)) || !attr.path().to_token_stream().to_string().starts_with("tauri"));
        assert!(is_bare, "{}: 인자의 이름을 바꾸는 설정은 이 검사가 모른다", command.sig.ident);
    }
    found.iter().map(|command| (command.sig.ident.to_string(), shape(command))).collect()
}

/// 표에서 (FindingRef)라고 적은 명령은 그 칸을 인자로 하나씩 펼쳐 받는다.
fn finding_ref() -> BTreeMap<String, String> {
    let is_it = |item: Item| if let Item::Struct(one) = item { (one.ident == "FindingRef").then_some(one) } else { None };
    let found = syn::parse_file(IPC).unwrap().items.into_iter().find_map(is_it).unwrap();
    let imports = imports(IPC);
    found.fields.iter().map(|field| (camel(&field.ident.as_ref().unwrap().to_string()), full_name(&field.ty, &imports))).collect()
}

fn promised() -> BTreeMap<String, Shape> {
    let imports = imports(TABLE);
    let full = |text: &str| full_name(&syn::parse_str(text).unwrap(), &imports);
    let table = commands(&ts_rs::Config::default());
    let ours = table.into_iter().filter(|one| COMMAND_NAMES.contains(&one.name));
    ours.map(|one| {
        let base = match one.base.as_deref() {
            None => BTreeMap::new(),
            Some("FindingRef") => finding_ref(),
            Some(other) => panic!("{}: {other}을(를) 펼쳐 받는 첫 명령이다. 이 검사에 더한다", one.name),
        };
        let own = one.rust_args.iter().map(|(name, ty)| ((*name).to_owned(), full(ty)));
        let args = base.into_iter().chain(own).collect();
        (one.name.to_owned(), Shape { args, result: full(one.rust_result) })
    })
    .collect()
}

#[test]
fn commands_have_the_names_and_types_in_the_contract() {
    assert_eq!(real(&sources()), promised());
}

#[test]
fn the_app_registers_exactly_the_commands_it_may_be_asked_for() {
    let (_, rest) = APP.split_once("generate_handler![").unwrap();
    let list = rest.split_once(']').unwrap().0.split(',').map(str::trim).filter(|one| !one.is_empty());
    let registered: BTreeSet<&str> = list.map(|one| one.strip_prefix("commands::").unwrap().rsplit("::").next().unwrap()).collect();
    assert_eq!(registered, COMMAND_NAMES.iter().copied().collect());
    assert_eq!(APP.matches("generate_handler!").count(), 1);
}

/// 데모에서는 밖으로 보내지 않는다(DM-4). 없는 명령은 부를 수 없다.
#[test]
fn the_alert_test_and_the_ai_question_are_not_registered_yet() {
    for name in ["alert_channel_test", "ai_ask"] {
        assert!(commands(&ts_rs::Config::default()).iter().any(|one| one.name == name), "계약에서 이름이 바뀌었다: {name}");
        assert!(!COMMAND_NAMES.contains(&name) && !APP.contains(name), "{name}");
    }
}

/// 이 검사가 정말 알아보는지, 명령을 하나씩 어긋나게 고쳐 본다.
#[test]
fn notices_every_kind_of_mismatch() {
    let sources = sources();
    for (file, from, to) in [
        ("settings.rs", "change: SettingsChange)", "changes: SettingsChange)"),
        ("settings.rs", "change: SettingsChange)", "change: Settings)"),
        ("settings.rs", "Result<Settings, AppError>", "Result<SettingsChange, AppError>"),
        ("updates.rs", "Result<Option<UpdateInfo>, AppError>", "Result<UpdateInfo, AppError>"),
        ("updates.rs", "(app: AppHandle<R>) -> Result<Option", "(app: AppHandle<R>, force: bool) -> Result<Option"),
        ("updates.rs", "fn update_check<", "fn update_look<"),
        ("updates.rs", "use crate::contracts::ipc::{", "use crate::contracts::screen::{"),
        ("home.rs", "Channel<HomeUpdate>", "Channel<TargetDetail>"),
        // FindingRef를 펼친 칸의 이름, 타입, 빠진 것
        ("findings.rs", "finding_id: String", "id: String"),
        ("findings.rs", "opened_at: IsoTime", "opened_at: String"),
        ("findings.rs", "    service_id: String,\n", ""),
        ("findings.rs", "folded: bool", "folded: Option<bool>"),
        ("ai.rs", "use crate::contracts::common::IsoTime;", "use crate::contracts::screen::IsoTime;"),
    ] {
        let source = &sources[file];
        assert!(source.contains(from), "{file}: {from}");
        let changed: Sources =
            sources.iter().map(|(name, text)| (name.clone(), if name == file { source.replacen(from, to, 1) } else { text.clone() })).collect();
        assert_ne!(real(&changed), promised(), "{file}: {to}");
    }
    let without: Sources = sources.iter().filter(|(name, _)| *name != "links.rs").map(|(name, text)| (name.clone(), text.clone())).collect();
    assert_ne!(real(&without), promised(), "파일 하나를 통째로 빠뜨렸다");
}

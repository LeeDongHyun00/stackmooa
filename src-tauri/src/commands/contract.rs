//! 실제 명령이 계약의 표와 같은지 소스를 읽어 견준다.
//!
//! 명령의 이름, 인자의 이름과 타입, 결과의 타입 가운데 하나만 달라도 떨어진다. 이벤트는 견줄 것이 없다.
//! `events::send`가 내용의 타입에서 이름을 얻고, 다른 길로 보내는 것은 clippy가 막는다.

use std::collections::{BTreeMap, BTreeSet};

use quote::ToTokens;
use syn::{FnArg, GenericArgument, Item, ItemFn, Pat, PathArguments, ReturnType, Type, UseTree};

use crate::COMMAND_NAMES;
use crate::contracts::commands::commands;

const COMMANDS: &str = include_str!("mod.rs");
const APP: &str = include_str!("../app.rs");
const TABLE: &str = include_str!("../contracts/commands.rs");
/// Tauri가 채워 주는 인자. 화면은 보내지 않는다.
const INJECTED: [&str; 5] = ["AppHandle", "State", "Window", "Webview", "WebviewWindow"];
const PLAIN: [&str; 10] = ["Option", "Vec", "String", "BTreeMap", "bool", "u32", "i64", "f64", "str", "Channel"];

#[derive(Debug, PartialEq)]
struct Shape {
    args: BTreeMap<String, String>,
    result: String,
}

/// 타입의 이름이 어느 모듈에서 왔는지까지 적는다. 이름만 같은 다른 타입을 알아본다.
type Imports = BTreeMap<String, String>;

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

fn real(source: &str) -> BTreeMap<String, Shape> {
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

fn promised() -> BTreeMap<String, Shape> {
    let imports = imports(TABLE);
    let full = |text: &str| full_name(&syn::parse_str(text).unwrap(), &imports);
    let table = commands(&ts_rs::Config::default());
    let ours = table.into_iter().filter(|one| COMMAND_NAMES.contains(&one.name));
    ours.map(|one| {
        assert!(one.base.is_none(), "{}: FindingRef를 펼쳐 받는 첫 명령이다. 이 검사에 더한다", one.name);
        let args = one.rust_args.iter().map(|(name, ty)| ((*name).to_owned(), full(ty))).collect();
        (one.name.to_owned(), Shape { args, result: full(one.rust_result) })
    })
    .collect()
}

#[test]
fn commands_have_the_names_and_types_in_the_contract() {
    assert_eq!(real(COMMANDS), promised());
}

#[test]
fn the_app_registers_exactly_the_commands_it_may_be_asked_for() {
    let (_, rest) = APP.split_once("generate_handler![").unwrap();
    let list = rest.split_once(']').unwrap().0.split(',').map(str::trim).filter(|one| !one.is_empty());
    let registered: BTreeSet<&str> = list.map(|one| one.strip_prefix("commands::").unwrap()).collect();
    assert_eq!(registered, COMMAND_NAMES.iter().copied().collect());
    assert_eq!(APP.matches("generate_handler!").count(), 1);
}

/// 이 검사가 정말 알아보는지, 명령을 하나씩 어긋나게 고쳐 본다.
#[test]
fn notices_every_kind_of_mismatch() {
    let source = COMMANDS.replace("\r\n", "\n");
    for (from, to) in [
        ("change: SettingsChange)", "changes: SettingsChange)"),
        ("change: SettingsChange)", "change: Settings)"),
        ("Result<Settings, AppError>", "Result<SettingsChange, AppError>"),
        ("Result<Option<UpdateInfo>, AppError>", "Result<UpdateInfo, AppError>"),
        ("fn update_check(app: AppHandle)", "fn update_check(app: AppHandle, force: bool)"),
        ("fn update_check(", "fn update_look("),
        ("use crate::contracts::ipc::{", "use crate::contracts::screen::{"),
    ] {
        assert!(source.contains(from), "{from}");
        assert_ne!(real(&source.replacen(from, to, 1)), promised(), "{to}");
    }
}

//! Reads the source of the whole app: nothing in the build can send anything but GET, and nothing can change a host.

use std::fs;
use std::path::{Path, PathBuf};

use quote::ToTokens;
use syn::{Attribute, File, ImplItem, Item};

const SENDER: &str = "net/http.rs";
/// Asks the update server for its status code, without a token.
const UPDATES: &str = "updates/mod.rs";
/// Needs only the type for addresses, which can't send anything.
const ADDRESS: &str = "net/address.rs";
/// Open the user's own site, without a token and only at addresses they checked themselves. `probe/tests.rs` reads their source.
const PROBE: [&str; 2] = ["probe/wire.rs", "probe/certificate.rs"];

/// Everything in reqwest that sends something else, sends a body, or takes back what `builder` decided
const NEVER: &[&str] = &[
    "post",
    "put",
    "patch",
    "delete",
    "head",
    "request",
    "execute",
    "body",
    "json",
    "form",
    "multipart",
    "bearer_auth",
    "basic_auth",
    "Method",
    "Request",
    "RequestBuilder",
    "blocking",
    "Proxy",
    "proxy",
    "resolve",
    "resolve_to_addrs",
    "dns_resolver",
    "custom",
    "limited",
    "default_headers",
    "connection_verbose",
    "cookie_store",
    "use_preconfigured_tls",
    "tls_sslkeylogfile",
    "tls_certs_only",
    "tls_certs_merge",
    "tls_backend_preconfigured",
    "http1_ignore_invalid_headers_in_responses",
];
/// Other ways to the network
const OTHER_WAYS: &[&str] = &[
    "TcpStream",
    "TcpListener",
    "TcpSocket",
    "UdpSocket",
    "UnixStream",
    "hyper",
    "hyper_util",
    "hyper_rustls",
    "tokio_rustls",
    "ureq",
    "curl",
    "isahc",
    "attohttpc",
    "surf",
    "tungstenite",
    "minreq",
    "ehttp",
    "native_tls",
    "rustls",
    "awc",
    "reqwest_middleware",
    "h2",
];

/// Path below `src` and the words of the code that ends up in the build
struct Source {
    path: String,
    words: Vec<String>,
}

impl Source {
    fn has(&self, word: &str) -> bool {
        self.words.iter().any(|one| one == word)
    }

    fn count(&self, code: &str) -> usize {
        let code: Vec<&str> = code.split(' ').collect();
        // A typing mistake would count nothing, for ever.
        assert!(code.iter().all(|word| split(word).eq(&[*word])), "{code:?} is not split into words");
        self.words.windows(code.len()).filter(|part| part.iter().eq(code.iter())).count()
    }
}

fn is_for_tests(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| attr.to_token_stream().to_string().replace(' ', "") == "#[cfg(test)]")
}

fn attrs(item: &Item) -> &[Attribute] {
    match item {
        Item::Const(one) => &one.attrs,
        Item::Enum(one) => &one.attrs,
        Item::Fn(one) => &one.attrs,
        Item::Impl(one) => &one.attrs,
        Item::Mod(one) => &one.attrs,
        Item::Static(one) => &one.attrs,
        Item::Struct(one) => &one.attrs,
        Item::Trait(one) => &one.attrs,
        Item::Type(one) => &one.attrs,
        Item::Use(one) => &one.attrs,
        _ => &[],
    }
}

/// Without everything that only tests have. The names of test modules in other files go to `left_out`.
fn built(items: Vec<Item>, left_out: &mut Vec<String>) -> Vec<Item> {
    let mut kept = Vec::new();
    for mut item in items {
        if is_for_tests(attrs(&item)) {
            if let Item::Mod(one) = &item {
                left_out.push(one.ident.to_string());
            }
            continue;
        }
        match &mut item {
            Item::Impl(one) => one.items.retain(|part| !matches!(part, ImplItem::Fn(part) if is_for_tests(&part.attrs))),
            Item::Mod(one) => {
                if let Some((_, items)) = &mut one.content {
                    *items = built(std::mem::take(items), &mut Vec::new());
                }
            }
            _ => {}
        }
        kept.push(item);
    }
    kept
}

fn words(items: &[Item]) -> Vec<String> {
    items.iter().flat_map(|item| split(&item.to_token_stream().to_string())).collect()
}

/// Names and signs one by one, whatever the spacing of the token stream is. Texts in quotes fall apart too, which does no harm.
fn split(code: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    let mut in_name = false;
    for letter in code.chars() {
        let is_name = letter.is_alphanumeric() || letter == '_';
        match words.last_mut() {
            Some(last) if in_name && is_name => last.push(letter),
            _ if letter.is_whitespace() => {}
            _ => words.push(letter.to_string()),
        }
        in_name = is_name;
    }
    words
}

fn walk(folder: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            walk(&path, files);
        } else if path.extension().is_some_and(|end| end == "rs") {
            files.push(path);
        }
    }
}

/// Comments for the documentation would count as code.
fn without_comments(file: &Path) -> String {
    let text = fs::read_to_string(file).unwrap();
    text.lines().filter(|line| !line.trim_start().starts_with("//")).map(|line| format!("{line}\n")).collect()
}

fn sources() -> Vec<Source> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    walk(&root, &mut files);
    let mut test_places = Vec::new();
    let mut found = Vec::new();
    for file in files {
        let File { items, .. } = syn::parse_file(&without_comments(&file)).unwrap();
        let mut test_modules = Vec::new();
        let words = words(&built(items, &mut test_modules));
        let is_root = ["mod.rs", "lib.rs", "main.rs"].iter().any(|name| file.ends_with(name));
        let below = if is_root { file.parent().unwrap().to_path_buf() } else { file.with_extension("") };
        test_places.extend(test_modules.into_iter().map(|name| below.join(name)));
        found.push((file, words));
    }
    let is_built = |file: &Path| !test_places.iter().any(|place| file.starts_with(place) || file == place.with_extension("rs"));
    let name = |file: &Path| file.strip_prefix(&root).unwrap().to_str().unwrap().replace('\\', "/");
    found.into_iter().filter(|(file, _)| is_built(file)).map(|(file, words)| Source { path: name(&file), words }).collect()
}

fn source(path: &str) -> Source {
    sources().into_iter().find(|source| source.path == path).unwrap()
}

#[test]
fn leaves_out_what_only_tests_have_and_nothing_else() {
    let paths: Vec<String> = sources().into_iter().map(|source| source.path).collect();
    for built in ["lib.rs", "net/mod.rs", SENDER, ADDRESS, UPDATES, PROBE[0], PROBE[1], "budget/gate.rs", "store/mod.rs"] {
        assert!(paths.iter().any(|path| path == built), "{built}");
    }
    for test in ["probe/tests.rs", "probe/tests/rounds.rs", "net/tests.rs", "net/fake.rs", "net/only_get.rs", "budget/tests.rs", "testing.rs"] {
        assert!(!paths.iter().any(|path| path == test), "{test}");
    }
    // The doors to other hosts
    for source in sources() {
        assert!(!source.has("for_tests"), "{}", source.path);
    }
}

#[test]
fn only_one_file_talks_to_the_providers() {
    for source in sources() {
        let allowed = [SENDER, UPDATES, ADDRESS].contains(&source.path.as_str());
        assert!(allowed || !source.has("reqwest"), "{} uses reqwest", source.path);
        for &way in OTHER_WAYS.iter().filter(|_| !PROBE.contains(&source.path.as_str())) {
            // The choice of the crypto module and the type of an error
            let known = ["rustls : : crypto : : ring : : default_provider ( )", "rustls : : Error"].map(|code| source.count(code)).iter().sum::<usize>();
            let is_provider_choice = way == "rustls" && source.path == SENDER && source.count("rustls") == known;
            assert!(is_provider_choice || !source.has(way), "{} uses {way}", source.path);
        }
        // This scan would not see code that comes in from elsewhere.
        let included = usize::from(source.path == "lib.rs" && source.count("include ! ( \" command_names . rs \" )") == 1);
        // The word alone can also stand in a text.
        let renamed = [": : include", "include as"].map(|code| source.count(code)).iter().sum::<usize>();
        assert!(source.count("include !") == included && renamed == 0 && source.count("# [ path") == 0, "{}", source.path);
    }
    assert_eq!(source(ADDRESS).count("reqwest"), 1);
    assert_eq!(source(ADDRESS).count("use reqwest : : Url ;"), 1);
}

#[test]
fn the_build_has_no_way_to_send_anything_but_get() {
    let sender = source(SENDER);
    for &word in NEVER {
        // Our own field has this name too. Only the call sends something.
        let found = if word == "body" { sender.count(". body (") } else { sender.count(word) };
        assert_eq!(found, 0, "{word}");
    }
    assert_eq!(sender.count(". send ("), 1);
    assert_eq!(sender.count("self . 0 . get ( address . url ( )"), 1);
    assert_eq!(sender.count("Client : : builder"), 1);
    // An answer without a length ends differently in HTTP/2, and another package could switch it on.
    assert_eq!(sender.count(". http1_only ( )"), 1);
    assert_eq!(sender.count("Client : : new"), 0);
    assert_eq!(sender.count(". retry ( retry : : never ( ) )"), 1, "repeats nobody counts");
}

#[test]
fn the_update_check_sends_get_and_no_header() {
    let updates = source(UPDATES);
    assert_eq!(updates.count("reqwest"), 1);
    assert_eq!(updates.count("reqwest : : Client : : builder ( ) . timeout ( CHECK_TIMEOUT ) . build ( ) ? . get ( endpoint ) . send ( )"), 1);
}

#[test]
fn certificates_are_always_checked_and_redirects_never_followed() {
    let sender = source(SENDER);
    assert!(
        !sender.words.iter().any(|word| word.contains("danger") || word.contains("tls_built_in") || word.contains("root_cert") || word.contains("tls_backend"))
    );
    assert_eq!(sender.count("redirect ( redirect : : Policy : : none ( ) )"), 1);
    assert_eq!(sender.count("redirect ("), 1);
    assert_eq!(sender.count("https_only ( true )"), 1);
    assert_eq!(sender.count("https_only"), 1);
}

#[test]
fn no_setting_and_no_variable_can_change_a_host() {
    for source in sources().into_iter().filter(|source| source.path.starts_with("net/")) {
        for word in ["set_host", "set_ip_host", "set_scheme", "set_port", "set_username", "set_password"] {
            assert!(!source.has(word), "{} uses {word}", source.path);
        }
        assert_eq!(source.count(". join ("), 0, "{}", source.path);
        for word in ["env", "feature", "option_env", "Url"] {
            // The version of the app is the one thing read, and while building.
            let fine = match (source.path.as_str(), word) {
                (SENDER, "env") => source.count("env ! ( \" CARGO_PKG_VERSION \" )") == 1 && source.count("env") == 1,
                (ADDRESS, "Url") => source.count("Url : : parse") == 1,
                _ => !source.has(word),
            };
            assert!(fine, "{} uses {word}", source.path);
        }
    }
}

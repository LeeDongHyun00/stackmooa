//! What a person sets for the service: the address, the word and the path the site is looked at with

use std::sync::Mutex;

use tauri::Url;

use super::locked;
use crate::collect::read::life::is_name;
use crate::contracts::ipc::{AppError, ServiceSettings, ServiceSettingsChange};
use crate::errors;
use crate::redact::clean;
use crate::store::Store;

const LONGEST_WORD: usize = 200;
const LONGEST_PATH: usize = 500;

pub fn get(store: &Store, service_id: &str) -> Result<ServiceSettings, AppError> {
    store.service_settings(service_id)?.ok_or_else(errors::not_found)
}

pub fn set(store: &Store, service_id: &str, change: ServiceSettingsChange) -> Result<ServiceSettings, AppError> {
    // Two changes at once would each write back what the other one had not seen yet.
    static ONE_BY_ONE: Mutex<()> = Mutex::new(());
    let _turn = locked(&ONE_BY_ONE);
    let old = get(store, service_id)?;
    let new = ServiceSettings {
        site_keyword: changed(change.site_keyword, old.site_keyword, word)?,
        health_path: changed(change.health_path, old.health_path, path)?,
        main_domain: changed(change.main_domain, old.main_domain, domain)?,
        saves_table: changed(change.saves_table, old.saves_table, table)?,
    };
    if store.save_service_settings(service_id, &new)? { Ok(new) } else { Err(errors::not_found()) }
}

fn changed(change: Option<Option<String>>, old: Option<String>, read: impl Fn(&str) -> Option<String>) -> Result<Option<String>, AppError> {
    match change {
        None => Ok(old),
        Some(None) => Ok(None),
        Some(Some(text)) => read(clean(&text).trim()).map(Some).ok_or_else(errors::invalid_input),
    }
}

fn word(text: &str) -> Option<String> {
    let fits = !text.is_empty() && text.chars().count() <= LONGEST_WORD;
    fits.then(|| text.to_owned())
}

/// A path on the same host and nothing else: `//evil.example` or a backslash would lead to another one.
fn path(text: &str) -> Option<String> {
    let base = Url::parse("https://site.invalid/").ok()?;
    let url = base.join(text).ok()?;
    let is_path = text.starts_with('/') && text.len() <= LONGEST_PATH && url.query().is_none() && url.fragment().is_none();
    (is_path && url.origin() == base.origin() && url.path() == text).then(|| text.to_owned())
}

fn table(text: &str) -> Option<String> {
    is_name(text).then(|| text.to_owned())
}

/// The name of a host in the letters of the internet. Whether its address is a public one is looked at before every request.
fn domain(text: &str) -> Option<String> {
    let url = Url::parse(&format!("https://{text}/")).ok()?;
    let host = url.domain()?;
    let is_bare = url.as_str() == format!("https://{host}/");
    (is_bare && host.contains('.') && !host.ends_with('.') && !text.contains('/')).then(|| host.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;

    #[test]
    fn takes_only_a_path_on_the_same_host() {
        for text in ["/", "/api/health", "/a-b_c/1"] {
            assert_eq!(path(text).as_deref(), Some(text));
        }
        for text in ["", "api", "//evil.example", "/\\evil.example", "/a?b=1", "/a#b", "/../a", "https://evil.example/a", "/a b", "/a\nb"] {
            assert_eq!(path(text), None, "{text:?}");
        }
    }

    #[test]
    fn takes_only_the_name_of_a_host() {
        assert_eq!(domain("Shop.Example.com").as_deref(), Some("shop.example.com"));
        assert_eq!(domain("한글.example").as_deref(), Some("xn--bj0bj06e.example"));
        for text in ["", "localhost", "127.0.0.1", "[::1]", "a.example/x", "a.example:8080", "u@a.example", "https://a.example", "a.example.", "a.example?x"] {
            assert_eq!(domain(text), None, "{text:?}");
        }
    }

    #[test]
    fn a_missing_field_stays_and_null_clears_it() {
        let dir = TempDir::new();
        let store = Store::open(&dir.path().join("a.db")).unwrap();
        let service = crate::contracts::ipc::ServiceSummary { id: "s".to_owned(), name: "Shop".to_owned() };
        store.create_service(&service, &[], 1).unwrap();
        let send = |text: &str| set(&store, "s", serde_json::from_str(text).unwrap());
        send(r#"{"siteKeyword":" Cart ","mainDomain":"shop.example","savesTable":"주문"}"#).unwrap();
        let now = send(r#"{"siteKeyword":null,"healthPath":"/up"}"#).unwrap();
        let wanted = ServiceSettings {
            site_keyword: None,
            health_path: Some("/up".to_owned()),
            main_domain: Some("shop.example".to_owned()),
            saves_table: Some("주문".to_owned()),
        };
        assert_eq!((&now, &get(&store, "s").unwrap()), (&wanted, &wanted));
        assert!(send(r#"{"siteKeyword":"","healthPath":null}"#).is_err());
        assert!(send(r#"{"savesTable":"kim@shop.example"}"#).is_err() && send(r#"{"savesTable":"(other)"}"#).is_err());
        assert_eq!(get(&store, "s").unwrap(), wanted, "all or nothing");
        assert!(get(&store, "t").is_err());
    }
}

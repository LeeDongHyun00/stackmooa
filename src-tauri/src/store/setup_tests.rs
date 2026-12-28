use super::{NewProject, Store, StoredConnection};
use crate::contracts::ingest::Provider;
use crate::contracts::ipc::{ConnectionStatus, ExpirySource, ServiceSettings, ServiceSummary};
use crate::testing::TempDir;

fn connection(id: &str, provider: Provider) -> StoredConnection {
    StoredConnection {
        id: id.to_owned(),
        provider,
        secret_ref: format!("secret-{id}"),
        status: ConnectionStatus::Ok,
        expires_ms: Some(5),
        expiry_source: ExpirySource::User,
        created_ms: 1,
    }
}

fn project(connection: &str, provider: Provider, provider_id: &str) -> NewProject {
    NewProject {
        id: format!("id-{provider_id}"),
        connection_id: connection.to_owned(),
        provider,
        provider_id: provider_id.to_owned(),
        name: "Shop".to_owned(),
        region: None,
        organization: None,
    }
}

fn shop() -> ServiceSummary {
    ServiceSummary { id: "s".to_owned(), name: "Shop".to_owned() }
}

fn aliases(store: &Store) -> Vec<(String, String, Option<String>)> {
    store.projects("s").unwrap().into_iter().map(|one| (one.alias, one.provider_id, one.connection_id)).collect()
}

fn row(alias: &str, provider_id: &str, connection: Option<&str>) -> (String, String, Option<String>) {
    (alias.to_owned(), provider_id.to_owned(), connection.map(str::to_owned))
}

#[test]
fn a_service_comes_whole_and_only_once() {
    let dir = TempDir::new();
    let store = Store::open(&dir.path().join("a.db")).unwrap();
    assert_eq!(store.service().unwrap(), None);
    let foreign = [project("nobody", Provider::Vercel, "v")];
    assert!(store.create_service(&shop(), &foreign, 1).is_err());
    assert_eq!(store.service().unwrap(), None, "no service without its projects");

    store.add_connection(&connection("a", Provider::Vercel), &[]).unwrap();
    store.add_connection(&connection("b", Provider::Supabase), &[]).unwrap();
    let both = [project("a", Provider::Vercel, "v"), project("b", Provider::Supabase, "s")];
    assert!(store.create_service(&shop(), &both, 1).unwrap());
    assert!(!store.create_service(&ServiceSummary { id: "t".to_owned(), ..shop() }, &both, 2).unwrap());
    assert_eq!(store.service().unwrap(), Some(shop()));
    assert_eq!(aliases(&store), [row("r1", "v", Some("a")), row("r2", "s", Some("b"))]);
    assert_eq!(store.connections().unwrap(), [connection("a", Provider::Vercel), connection("b", Provider::Supabase)]);
}

#[test]
fn a_project_that_is_connected_again_keeps_its_alias_and_no_other_gets_it() {
    let dir = TempDir::new();
    let store = Store::open(&dir.path().join("a.db")).unwrap();
    store.add_connection(&connection("a", Provider::Vercel), &[]).unwrap();
    store.create_service(&shop(), &[project("a", Provider::Vercel, "v")], 1).unwrap();
    assert!(!store.add_project("s", &project("a", Provider::Vercel, "w")).unwrap(), "one project of a provider at a time");

    store.remove_connection("a").unwrap();
    assert_eq!(aliases(&store), [row("r1", "v", None)], "the project stays without its connection");
    store.add_connection(&connection("b", Provider::Supabase), &["v"]).unwrap();
    assert_eq!(aliases(&store), [row("r1", "v", None)], "another provider can have the same id");
    store.add_connection(&connection("c", Provider::Vercel), &["x", "v"]).unwrap();
    assert_eq!(aliases(&store), [row("r1", "v", Some("c"))]);

    store.remove_connection("c").unwrap();
    store.add_connection(&connection("d", Provider::Vercel), &["w"]).unwrap();
    assert!(store.add_project("s", &project("d", Provider::Vercel, "w")).unwrap());
    assert_eq!(aliases(&store), [row("r1", "v", None), row("r2", "w", Some("d"))]);
    store.remove_connection("d").unwrap();
    store.add_connection(&connection("e", Provider::Vercel), &[]).unwrap();
    assert!(store.add_project("s", &project("e", Provider::Vercel, "v")).unwrap());
    assert_eq!(aliases(&store), [row("r1", "v", Some("e")), row("r2", "w", None)]);
    store.remove_connection("e").unwrap();
    store.add_connection(&connection("f", Provider::Vercel), &["v", "w"]).unwrap();
    assert_eq!(aliases(&store), [row("r1", "v", None), row("r2", "w", None)], "never two at a time: the person chooses");
    let swap = |visible: &[&str]| store.change_secret("f", "new", (None, ExpirySource::Unknown), visible, 9).unwrap();
    assert!(swap(&["w"]));
    assert_eq!(aliases(&store), [row("r1", "v", None), row("r2", "w", Some("f"))], "a swapped token finds it too");
    assert!(swap(&["v", "w"]));
    assert_eq!(aliases(&store), [row("r1", "v", None), row("r2", "w", Some("f"))], "nothing beside the one that is watched");
}

#[test]
fn a_new_token_leaves_everything_else_as_it_was() {
    let dir = TempDir::new();
    let store = Store::open(&dir.path().join("a.db")).unwrap();
    let old = StoredConnection { status: ConnectionStatus::Invalid, ..connection("a", Provider::Vercel) };
    store.add_connection(&old, &[]).unwrap();
    assert!(store.change_secret("a", "new", (None, ExpirySource::Unknown), &[], 9).unwrap());
    let new = StoredConnection { secret_ref: "new".to_owned(), expires_ms: None, expiry_source: ExpirySource::Unknown, ..connection("a", Provider::Vercel) };
    assert_eq!(store.connections().unwrap(), [new]);
    assert!(!store.change_secret("b", "new", (None, ExpirySource::Unknown), &[], 9).unwrap());
}

#[test]
fn the_settings_of_a_service_go_there_and_back() {
    let dir = TempDir::new();
    let store = Store::open(&dir.path().join("a.db")).unwrap();
    store.create_service(&shop(), &[], 1).unwrap();
    let empty = ServiceSettings { site_keyword: None, health_path: None, main_domain: None, saves_table: None };
    assert_eq!(store.service_settings("s").unwrap(), Some(empty.clone()));
    let filled = ServiceSettings { site_keyword: Some("장바구니".to_owned()), ..empty };
    assert!(store.save_service_settings("s", &filled).unwrap());
    assert_eq!(store.service_settings("s").unwrap(), Some(filled.clone()));
    assert_eq!(store.service_settings("t").unwrap(), None);
    assert!(!store.save_service_settings("t", &filled).unwrap());
}

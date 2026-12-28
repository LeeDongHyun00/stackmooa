//! From the look to the records, with a service whose domains are known

use super::*;
use crate::contracts::SchemaVersion;
use crate::contracts::common::{Capability, ItemId, Reading, TargetId};
use crate::contracts::ingest::{CoverageTag, CoverageUpdate, IngestBatch, IngestItem, IngestSource, Provider, Scalar, SourceKind};
use crate::contracts::ipc::{ConnectionStatus, ExpirySource, ServiceSettings, ServiceSummary};
use crate::probe::round::{say_nobody_looks, sites, try_to_look, try_to_look_at_others, try_to_look_for_files};
use crate::store::{Incoming, NewProject, Progress, Store, StoredConnection, iso, read_test_sql};
use crate::testing::TempDir;

const MINUTE: i64 = 60_000;
const SITE: &str = "site@r1";

struct Shop {
    _dir: TempDir,
    store: Store,
    net: Net,
    prober: Prober,
    clock: Arc<FakeClock>,
}

impl Shop {
    fn new(net: Net, names: &[(&str, bool)]) -> Self {
        let dir = TempDir::new();
        let store = Store::open(&dir.path().join("a.db")).unwrap();
        let connection = StoredConnection {
            id: "c".to_owned(),
            provider: Provider::Vercel,
            secret_ref: "s".to_owned(),
            status: ConnectionStatus::Invalid,
            expires_ms: None,
            expiry_source: ExpirySource::User,
            created_ms: 1,
        };
        store.add_connection(&connection, &[]).unwrap();
        let project = NewProject {
            id: "p".to_owned(),
            connection_id: "c".to_owned(),
            provider: Provider::Vercel,
            provider_id: "v".to_owned(),
            name: "Shop".to_owned(),
            region: None,
            organization: None,
        };
        store.create_service(&ServiceSummary { id: "s".to_owned(), name: "Shop".to_owned() }, &[project], START_MS).unwrap();
        let (prober, clock) = net.prober();
        let shop = Self { _dir: dir, store, net, prober, clock };
        let names: serde_json::Map<_, _> = names.iter().map(|(name, is_verified)| ((*name).to_owned(), (*is_verified).into())).collect();
        let cursor = serde_json::json!({ "looks": { "successMs": START_MS }, "memory": { "domains": names, "isWhole": true } });
        let progress = Progress {
            collector_id: "vercel.domains".to_owned(),
            target_id: "vercel@r1".to_owned(),
            next_ms: START_MS,
            cursor,
            follows: serde_json::Value::Null,
            failures: 0,
        };
        shop.take_in(Vec::new(), Some(progress), START_MS);
        shop
    }

    fn take_in(&self, items: Vec<IngestItem>, progress: Option<Progress>, now: i64) {
        let source = IngestSource { kind: SourceKind::Live, collector: "vercel.domains".to_owned() };
        let batch = IngestBatch { schema_version: SchemaVersion, source, sent_at: iso(now).unwrap(), items };
        self.store.take_in(Incoming { service_id: "s".to_owned(), batch, progress }, now).unwrap();
    }

    fn set(&self, keyword: Option<&str>, health: Option<&str>) {
        let settings = ServiceSettings { site_keyword: keyword.map(str::to_owned), health_path: health.map(str::to_owned), ..ServiceSettings::default() };
        self.store.save_service_settings("s", &settings).unwrap();
    }

    /// The internet of this PC changes.
    fn change(&mut self, change: impl FnOnce(&mut Net)) {
        change(&mut self.net);
        let (prober, clock) = self.net.prober();
        clock.advance(self.now() - START_MS);
        (self.prober, self.clock) = (prober, clock);
    }

    fn now(&self) -> i64 {
        self.clock.now().wall_ms
    }

    fn look(&self) {
        let site = sites(&self.store, self.now()).unwrap().0.remove(0);
        block_on(try_to_look(&self.prober, &self.store, &site, Hour(self.clock.now()))).unwrap();
        block_on(try_to_look_at_others(&self.prober, &self.store, &site, Hour(self.clock.now()), 0)).unwrap();
    }

    fn next_minute(&self) {
        self.clock.advance(MINUTE - self.now().rem_euclid(MINUTE));
    }

    fn look_for_files(&self) {
        let site = sites(&self.store, self.now()).unwrap().0.remove(0);
        block_on(try_to_look_for_files(&self.prober, &self.store, &site, Hour(self.clock.now()))).unwrap();
    }

    /// The newest value of each metric, written as name{labels}
    fn values(&self) -> BTreeMap<String, f64> {
        let mut found = BTreeMap::new();
        read_test_sql(
            &self.store,
            "SELECT s.metric, s.target_id, s.dims_json, p.value FROM metric_point p JOIN metric_series s ON s.id = p.series_id ORDER BY p.at_ms",
            |row| {
                let (metric, target, dims): (String, String, String) = (row.get(0).unwrap(), row.get(1).unwrap(), row.get(2).unwrap());
                found.insert(format!("{metric} {target} {dims}"), row.get(3).unwrap());
            },
        );
        found
    }

    fn value(&self, metric: &str) -> Option<f64> {
        let place = if metric == "probe.control_ok" { "client" } else { SITE };
        self.values().get(&format!("{metric} {place} {{}}")).copied()
    }

    /// None if nobody said it. `Some(None)`: known to be nothing
    fn fact(&self, name: &str, domain: Option<&str>) -> Option<Option<Scalar>> {
        let all = self.store.read(|view| view.facts_of("s", SITE, self.now() + MINUTE)).unwrap();
        all.into_iter().find(|one| one.fact == name && one.domain.as_deref() == domain).map(|one| one.value)
    }

    fn coverage(&self, item: ItemId) -> (Capability, Option<Reading>, Option<StatusReason>) {
        let all = self.store.read(|view| view.coverage("s", self.now())).unwrap();
        all.into_iter().find(|one| one.item_id == item).map(|one| (one.capability, one.reading, one.reason)).unwrap()
    }
}

fn text(value: &str) -> Option<Option<Scalar>> {
    Some(Some(Scalar::Text(value.to_owned())))
}

const READ: (Capability, Option<Reading>, Option<StatusReason>) = (Capability::On, Some(Reading::Ok), None);

fn unread(reason: StatusReason) -> (Capability, Option<Reading>, Option<StatusReason>) {
    (Capability::On, Some(Reading::Unavailable), Some(reason))
}

/// The key ran out, and the site is looked at all the same.
#[test]
fn an_open_site_is_written_down_with_all_its_domains() {
    let mut net = Net::new();
    net.site(SHOP, always(200, ""));
    net.site(WWW, always(500, ""));
    let shop = Shop::new(net, &[(SHOP, true), (WWW, true), ("new.shop.example", false)]);
    shop.look();
    assert_eq!((shop.value("probe.ok"), shop.value("probe.control_ok"), shop.value("tls.days_left")), (Some(1.0), Some(1.0), Some(67.0)));
    assert_eq!((shop.fact("probe.failure", None), shop.fact("tls.problem", None), shop.fact("dns.status", None)), (Some(None), Some(None), text("ok")));
    assert_eq!(shop.fact("probe.has_health_url", None), Some(Some(Scalar::Bool(false))));
    assert_eq!(shop.values()[&format!("probe.ok {SITE} {{\"domain\":\"{WWW}\"}}")], 0.0);
    assert_eq!(shop.fact("probe.failure", Some(WWW)), text("status"));
    assert_eq!([ItemId::In1, ItemId::In2, ItemId::In3].map(|item| shop.coverage(item)), [READ; 3], "one domain that fails is not the site");
}

#[test]
fn a_site_is_only_down_if_the_internet_works() {
    let mut net = Net::new();
    let _pages = net.is_there();
    let shop = Shop::new(net, &[(SHOP, true)]);
    shop.look();
    assert_eq!((shop.value("probe.ok"), shop.value("probe.control_ok")), (Some(0.0), Some(1.0)));
    assert_eq!((shop.fact("probe.failure", None), shop.fact("dns.status", None)), (text("dns"), text("failed")));
    assert_eq!((shop.coverage(ItemId::In1), shop.coverage(ItemId::In3)), (READ, READ));
    assert_eq!((shop.coverage(ItemId::In2), shop.fact("tls.problem", None)), (unread(StatusReason::Timeout), None), "nobody saw the certificate");

    let offline = Shop::new(Net::new(), &[(SHOP, true)]);
    offline.look();
    assert_eq!((offline.value("probe.ok"), offline.value("probe.control_ok")), (None, Some(0.0)));
    assert_eq!((offline.fact("probe.failure", None), offline.fact("dns.status", None)), (None, None));
    for item in [ItemId::In1, ItemId::In2, ItemId::In3] {
        assert_eq!(offline.coverage(item), unread(StatusReason::NetworkDown));
    }
}

/// The internet of this PC was gone for a moment: all three tries fail, and the control finds it back.
#[test]
fn a_moment_without_internet_is_not_blamed_on_the_site() {
    for (comes_back, opened) in [(true, Some(1.0)), (false, Some(0.0))] {
        let mut net = Net::new();
        let _pages = net.is_there();
        let asked = Mutex::new(BTreeMap::<String, u32>::new());
        let answers = move |path: &str| {
            let mut asked = asked.lock().unwrap();
            let number = asked.entry(path.to_owned()).or_default();
            *number += 1;
            let gone = if path == "/" { 3 } else { 1 };
            if comes_back && *number > gone { says(200, "") } else { Vec::new() }
        };
        let server = net.site(SHOP, Arc::new(answers));
        let shop = Shop::new(net, &[(SHOP, true)]);
        shop.set(None, Some("/up"));
        shop.look();
        assert_eq!((shop.value("probe.ok"), shop.value("probe.health_ok"), shop.value("probe.control_ok")), (opened, opened, Some(1.0)));
        assert_eq!((server.count(), shop.coverage(ItemId::In1)), (6, READ), "three tries and one more, and the health address twice");
        assert_eq!(shop.fact("probe.failure", None), if comes_back { Some(None) } else { text("connect") });
    }
}

/// A PC that only gets out through a proxy: the providers answer, and nothing that is asked directly does.
#[test]
fn a_closed_way_out_is_not_called_no_internet() {
    let shop = Shop::new(Net::new(), &[(SHOP, true)]);
    let provider = CoverageUpdate {
        tag: CoverageTag,
        item_id: ItemId::Op1,
        target: TargetId(SITE.replace("site", "functions")),
        capability: Capability::On,
        reading: Some(Reading::Ok),
        reason: None,
        missing_permissions: None,
        last_success_at: Some(iso(START_MS + 5000).unwrap()),
        last_attempt_at: Some(iso(START_MS + 5000).unwrap()),
        stale_after: Some(iso(START_MS + 10 * MINUTE).unwrap()),
    };
    shop.take_in(vec![IngestItem::Coverage(provider)], None, START_MS + 5000);
    shop.look();
    assert_eq!((shop.value("probe.ok"), shop.value("probe.control_ok")), (None, None));
    assert_eq!(shop.coverage(ItemId::In1), unread(StatusReason::BlockedOnTheWay));
}

#[test]
fn after_a_break_of_the_internet_the_old_values_stay_and_the_new_ones_follow() {
    let mut net = Net::new();
    net.site(SHOP, always(200, ""));
    let mut shop = Shop::new(net, &[(SHOP, true)]);
    shop.look();
    let mut gone = BTreeMap::new();
    shop.change(|net| gone = std::mem::take(&mut net.names));
    shop.next_minute();
    shop.look();
    assert_eq!((shop.value("probe.ok"), shop.value("probe.control_ok"), shop.coverage(ItemId::In1)), (Some(1.0), Some(0.0), READ), "one look says little");
    shop.next_minute();
    shop.look();
    assert_eq!(shop.coverage(ItemId::In1), unread(StatusReason::NetworkDown));
    shop.change(|net| net.names = gone);
    shop.next_minute();
    shop.look();
    assert_eq!((shop.value("probe.control_ok"), shop.coverage(ItemId::In1)), (Some(1.0), READ));
}

#[test]
fn a_wall_says_neither_open_nor_down() {
    let mut net = Net::new();
    net.site(SHOP, always(401, ""));
    let shop = Shop::new(net, &[(SHOP, true)]);
    shop.set(None, Some("/up"));
    shop.look();
    assert_eq!((shop.value("probe.ok"), shop.value("probe.health_ok"), shop.fact("probe.failure", None)), (None, None, None));
    assert_eq!((shop.coverage(ItemId::In1), shop.coverage(ItemId::In2)), (unread(StatusReason::SiteBlocksProbe), READ));
}

/// Only the health address itself says whether it is behind the wall too.
#[test]
fn a_wall_before_the_first_page_hides_no_answer_of_the_health_path() {
    for (status, is_healthy) in [(500, Some(0.0)), (200, Some(1.0)), (403, None), (302, None)] {
        let mut net = Net::new();
        net.site(SHOP, Arc::new(move |path| if path == "/up" { says(status, "") } else { says(401, "") }));
        let shop = Shop::new(net, &[(SHOP, true)]);
        shop.set(None, Some("/up"));
        shop.look();
        assert_eq!((shop.value("probe.ok"), shop.value("probe.health_ok")), (None, is_healthy), "the health address answers {status}");
        assert_eq!(shop.coverage(ItemId::In1), unread(StatusReason::SiteBlocksProbe));
    }
}

#[test]
fn the_health_path_has_a_value_of_its_own() {
    let mut net = Net::new();
    net.site(SHOP, Arc::new(|path| if path == "/up" { says(500, "") } else { says(200, "") }));
    let shop = Shop::new(net, &[(SHOP, true)]);
    shop.set(None, Some("/up"));
    shop.look();
    assert_eq!((shop.value("probe.ok"), shop.value("probe.health_ok")), (Some(1.0), Some(0.0)));
    assert_eq!(shop.fact("probe.has_health_url", None), Some(Some(Scalar::Bool(true))));
}

#[test]
fn a_site_without_a_domain_has_nothing_to_look_at() {
    let shop = Shop::new(Net::new(), &[("new.shop.example", false)]);
    shop.look();
    shop.look_for_files();
    for item in [ItemId::In1, ItemId::In2, ItemId::In3, ItemId::Se5] {
        assert_eq!(shop.coverage(item), (Capability::NotApplicable, None, Some(StatusReason::NoDomain)));
    }
    assert!(shop.values().is_empty());
}

#[test]
fn a_list_of_domains_nobody_reads_any_more_ends_the_looks() {
    let shop = Shop::new(Net::new(), &[(SHOP, true)]);
    assert_eq!(sites(&shop.store, START_MS + 6 * 1440 * MINUTE).unwrap().0.len(), 1);
    assert!(sites(&shop.store, START_MS + 7 * 1440 * MINUTE).unwrap().0.is_empty());
}

/// Whoever takes the connection away is not told that all is well, and not that the app is about to look either.
#[test]
fn a_site_nobody_looks_at_any_more_says_why() {
    let mut net = Net::new();
    net.site(SHOP, Arc::new(|path| if path == "/" { says(200, "") } else { says(404, "") }));
    let shop = Shop::new(net, &[(SHOP, true)]);
    shop.look();
    shop.look_for_files();
    let four = [ItemId::In1, ItemId::In2, ItemId::In3, ItemId::Se5];
    assert_eq!(four.map(|item| shop.coverage(item)), [READ; 4]);
    let say = |shop: &Shop| {
        let (sites, others) = sites(&shop.store, shop.now()).unwrap();
        assert!(sites.is_empty());
        for (spot, reason) in others {
            say_nobody_looks(&shop.store, &spot, reason, shop.now()).unwrap();
        }
    };
    let list = |looks: serde_json::Value| {
        let before = shop.store.read(|view| view.progress("s", "vercel.domains", "vercel@r1")).unwrap().unwrap();
        before.on_to(serde_json::json!({ "looks": looks }), START_MS, 0)
    };
    shop.next_minute();
    for (looks, reason) in
        [(serde_json::json!({}), StatusReason::NotCheckedYet), (serde_json::json!({ "reason": "token_invalid" }), StatusReason::TokenInvalid)]
    {
        shop.take_in(Vec::new(), Some(list(looks)), shop.now());
        say(&shop);
        assert_eq!(four.map(|item| shop.coverage(item)), [unread(reason); 4]);
    }
    shop.store.remove_connection("c").unwrap();
    say(&shop);
    assert_eq!(four.map(|item| shop.coverage(item)), [unread(StatusReason::NotConnected); 4]);
}

/// Does something while a look is on its way.
async fn meanwhile<L: Future>(look: L, act: impl FnOnce()) -> L::Output {
    let (mut look, mut act) = (std::pin::pin!(look), Some(act));
    let step = |context: &mut std::task::Context<'_>| {
        let state = look.as_mut().poll(context);
        if let Some(act) = act.take() {
            assert!(state.is_pending(), "it has only begun");
            act();
        }
        state
    };
    std::future::poll_fn(step).await
}

fn two_domains() -> Shop {
    let mut net = Net::new();
    net.site(SHOP, Arc::new(|path| if path == "/" { says(200, "") } else { says(404, "") }));
    net.site(WWW, always(200, ""));
    Shop::new(net, &[(SHOP, true), (WWW, true)])
}

/// "Not connected" is the last word, also over a look that was on its way when the connection was taken away.
#[test]
fn a_look_that_ends_after_the_connection_is_gone_changes_nothing() {
    for number in 0..3 {
        let shop = two_domains();
        let (site, hour) = (sites(&shop.store, shop.now()).unwrap().0.remove(0), Hour(shop.clock.now()));
        let disconnect = || {
            shop.store.remove_connection("c").unwrap();
            let (spot, reason) = sites(&shop.store, shop.now()).unwrap().1.remove(0);
            say_nobody_looks(&shop.store, &spot, reason, shop.now()).unwrap();
        };
        let ended = block_on(async {
            match number {
                0 => meanwhile(try_to_look(&shop.prober, &shop.store, &site, hour), disconnect).await,
                1 => meanwhile(try_to_look_at_others(&shop.prober, &shop.store, &site, hour, 0), disconnect).await,
                _ => meanwhile(try_to_look_for_files(&shop.prober, &shop.store, &site, hour), disconnect).await,
            }
        });
        ended.unwrap();
        assert_eq!(shop.values(), BTreeMap::new(), "{number}");
        let four = [ItemId::In1, ItemId::In2, ItemId::In3, ItemId::Se5];
        assert_eq!(four.map(|item| shop.coverage(item)), [unread(StatusReason::NotConnected); 4], "{number}");
    }
}

#[test]
fn an_open_file_is_kept_by_its_path_and_never_by_its_content() {
    let secret = "MADE_UP_SECRET=do-not-keep";
    let mut net = Net::new();
    net.site(SHOP, Arc::new(move |path| if path == "/.env" { says(200, secret) } else { says(404, "") }));
    let mut shop = Shop::new(net, &[(SHOP, true)]);
    shop.look_for_files();
    let open = |shop: &Shop| shop.store.read(|view| view.objects("s", "exposed.files", SITE, shop.now())).unwrap();
    let found = format!("{:?}", open(&shop));
    assert!(found.contains("/.env") && !found.contains("MADE_UP") && !found.contains("do-not-keep"));
    assert_eq!(shop.coverage(ItemId::Se5), READ);
    let next = |shop: &Shop| shop.store.read(|view| view.progress("s", "probe.exposed_files", "vercel@r1")).unwrap().unwrap().next_ms;
    assert!(next(&shop) - shop.now() <= 60 * MINUTE, "whoever closes it hears so the same hour");
    let kept: Vec<u8> = std::fs::read_dir(shop._dir.path()).unwrap().flat_map(|file| std::fs::read(file.unwrap().path()).unwrap_or_default()).collect();
    assert!(!kept.windows(11).any(|part| part == b"do-not-keep"));

    shop.change(|net| {
        net.names.clear();
        net.site(SHOP, always(404, ""));
    });
    shop.next_minute();
    shop.look_for_files();
    assert!(!format!("{:?}", open(&shop)).contains("ObjectNow"), "{:?}", open(&shop));
    assert!(next(&shop) - shop.now() > 23 * 60 * MINUTE);
}

/// One path that never answers must not keep a file quiet that was really found.
#[test]
fn an_open_file_is_told_though_another_path_does_not_answer() {
    let refuses = |path: &str| if path == "/.git/HEAD" { says(429, "") } else { says(404, "") };
    let mut net = Net::new();
    net.site(SHOP, Arc::new(move |path| if path == "/.env" { says(200, "MADE_UP=1") } else { refuses(path) }));
    let mut shop = Shop::new(net, &[(SHOP, true)]);
    let look_thrice = |shop: &Shop| {
        for _ in 0..3 {
            shop.look_for_files();
            shop.next_minute();
        }
    };
    look_thrice(&shop);
    let open = |shop: &Shop| shop.store.read(|view| view.objects("s", "exposed.files", SITE, shop.now())).unwrap().unwrap();
    assert_eq!(shop.coverage(ItemId::Se5), READ);
    assert_eq!((open(&shop).is_complete, open(&shop).objects.len()), (false, 1), "nothing is said about the path that did not answer");

    // The file is gone, but nobody can say so of the other path.
    shop.change(|net| {
        net.names.clear();
        net.site(SHOP, Arc::new(refuses));
    });
    look_thrice(&shop);
    assert_eq!(shop.coverage(ItemId::Se5).1, Some(Reading::Unavailable));
}

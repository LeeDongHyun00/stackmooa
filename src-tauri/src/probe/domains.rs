//! Which of the domains Vercel named are looked at, and which one stands for the site. The model is `scripts/stage1/lib/site.ts`.

use serde_json::Value;
use tauri::Url;

/// A list that was not read again for so long may name domains that belong to somebody else by now.
const COUNTS_FOR_MS: i64 = 7 * 24 * 60 * 60_000;

/// What the collector `vercel.domains` remembers. Domains that redirect or belong to a branch are not in it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Domains {
    /// Verified, and with an address that can be opened
    watchable: Vec<String>,
    /// The list was read to its end.
    pub is_whole: bool,
}

impl Domains {
    /// None as long as nobody read the list, or if that was too long ago.
    pub fn from_cursor(cursor: &Value, now_ms: i64) -> Option<Self> {
        let read_ms = cursor.pointer("/looks/successMs")?.as_i64()?;
        let memory = cursor.get("memory")?;
        let names = memory.get("domains")?.as_object()?;
        let verified = names.iter().filter(|(_, is_verified)| **is_verified == Value::Bool(true)).map(|(name, _)| name.as_str());
        let is_whole = memory.get("isWhole").and_then(Value::as_bool).unwrap_or(false);
        (now_ms.saturating_sub(read_ms) < COUNTS_FOR_MS).then(|| Self::new(verified, is_whole))
    }

    fn new<'a>(verified: impl Iterator<Item = &'a str>, is_whole: bool) -> Self {
        let names: Vec<Option<String>> = verified.filter(|name| !name.starts_with("*.")).map(host).collect();
        // With a name nobody understands, "there is no domain" would be wrong.
        let is_whole = is_whole && names.iter().all(Option::is_some);
        let mut watchable: Vec<String> = names.into_iter().flatten().collect();
        // Those somebody bought come before the ones Vercel gives away, then the shorter ones.
        watchable.sort_by(|a, b| (a.ends_with(".vercel.app"), a.len(), a).cmp(&(b.ends_with(".vercel.app"), b.len(), b)));
        Self { watchable, is_whole }
    }

    pub fn has(&self, host: &str) -> bool {
        self.watchable.iter().any(|name| name == host)
    }

    /// The one a person chose, or else the first. The order in which Vercel names them makes no difference.
    pub fn main(&self, chosen: Option<&str>) -> Option<&str> {
        let chosen = chosen.and_then(|chosen| self.watchable.iter().find(|name| *name == chosen));
        chosen.or_else(|| self.watchable.first()).map(String::as_str)
    }

    /// `most` of the others. If there are more, each gets its turn: `turn` counts the rounds.
    pub fn others(&self, main: &str, most: usize, turn: usize) -> Vec<&str> {
        let others: Vec<&str> = self.watchable.iter().map(String::as_str).filter(|name| *name != main).collect();
        let first = if others.len() > most { turn.wrapping_mul(most) % others.len() } else { 0 };
        others.iter().cycle().skip(first).take(most.min(others.len())).copied().collect()
    }
}

/// A name in the letters of the internet, and nothing but a name
fn host(name: &str) -> Option<String> {
    let url = Url::parse(&format!("https://{name}/")).ok()?;
    let host = url.domain().filter(|host| host.contains('.'))?;
    (url.as_str() == format!("https://{host}/")).then(|| host.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const NOW: i64 = 1_796_083_200_000;

    fn read(domains: &Value) -> Domains {
        Domains::from_cursor(&json!({ "looks": { "successMs": NOW }, "memory": { "domains": domains, "isWhole": true } }), NOW).unwrap()
    }

    #[test]
    fn a_name_is_only_a_name() {
        let all = read(&json!({ "한글.example": true, "Shop.example": true }));
        assert!(all.has("xn--bj0bj06e.example") && all.has("shop.example") && all.is_whole);
        let odd = read(&json!({ "shop.example:8080": true, "10.0.0.1": true, "a@b.example": true, "b.example/a": true, "localhost": true }));
        assert!(odd.main(None).is_none() && !odd.is_whole);
    }

    #[test]
    fn the_shortest_bought_domain_stands_for_the_site() {
        let all = read(&json!({ "a.vercel.app": true, "staging.shop.example": true, "shop.example": true, "*.shop.example": true, "new.example": false }));
        assert_eq!(all.main(None), Some("shop.example"));
        assert_eq!(all.main(Some("staging.shop.example")), Some("staging.shop.example"));
        assert_eq!(all.main(Some("new.example")), Some("shop.example"), "Vercel does not serve that one");
        assert_eq!(all.others("shop.example", 9, 3), ["staging.shop.example", "a.vercel.app"]);
        assert!(!all.has("*.shop.example") && !all.has("new.example"));
        assert_eq!(read(&json!({ "a.vercel.app": true })).main(None), Some("a.vercel.app"));
    }

    #[test]
    fn with_many_domains_each_gets_its_turn() {
        let names: serde_json::Map<_, _> = (0..12).map(|at| (format!("d{at:02}.example"), json!(true))).collect();
        let all = read(&Value::Object(names));
        let seen: std::collections::BTreeSet<&str> = (0..3).flat_map(|turn| all.others("d00.example", 5, turn)).collect();
        assert_eq!(seen.len(), 11);
    }

    #[test]
    fn a_list_nobody_read_or_an_old_one_names_nothing() {
        let list = |read_ms: Value| json!({ "looks": { "successMs": read_ms }, "memory": { "domains": { "shop.example": true } } });
        assert_eq!(Domains::from_cursor(&Value::Null, NOW), None);
        assert_eq!(Domains::from_cursor(&list(Value::Null), NOW), None);
        assert_eq!(Domains::from_cursor(&list(json!(NOW - COUNTS_FOR_MS)), NOW), None);
        assert_eq!(Domains::from_cursor(&json!({ "looks": { "successMs": NOW }, "memory": null }), NOW), None);
        assert!(Domains::from_cursor(&list(json!(NOW - COUNTS_FOR_MS + 1)), NOW).is_some_and(|all| !all.main(None).is_none() && !all.is_whole));
    }
}

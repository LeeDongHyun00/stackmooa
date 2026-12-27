//! Which Vercel project and which Supabase project may belong together. Only a suggestion: the app can't look whether it is right.

use super::projects::{List, Project};
use crate::contracts::ipc::{ServiceSuggestion, SuggestionWhy};

/// What people hang on the name of one half of the same service
const ENDINGS: [&str; 12] = ["web", "app", "api", "db", "prod", "dev", "production", "site", "frontend", "backend", "database", "supabase"];

/// Nothing unless exactly one answer fits. A list that is not whole can hold another one.
pub fn suggest(vercel: &[&List], supabase: &[&List]) -> Option<ServiceSuggestion> {
    if vercel.iter().chain(supabase).any(|list| !list.is_complete) {
        return None;
    }
    let [left, right] = [vercel, supabase].map(|lists| lists.iter().flat_map(|list| &list.projects).collect::<Vec<_>>());
    let id = |project: &Project| Some(project.choice_id.clone());
    match (left.as_slice(), right.as_slice()) {
        ([one], []) if supabase.is_empty() => Some(ServiceSuggestion { vercel: id(one), supabase: None, why: SuggestionWhy::OnlyOne }),
        ([], [one]) if vercel.is_empty() => Some(ServiceSuggestion { vercel: None, supabase: id(one), why: SuggestionWhy::OnlyOne }),
        _ => {
            let mut pairs = left.iter().flat_map(|one| right.iter().filter(|other| is_alike(&one.name, &other.name)).map(move |other| (one, other)));
            let (one, other) = pairs.next()?;
            pairs.next().is_none().then(|| ServiceSuggestion { vercel: id(one), supabase: id(other), why: SuggestionWhy::SimilarName })
        }
    }
}

fn is_alike(one: &str, other: &str) -> bool {
    let (one, other) = (stem(one), stem(other));
    !one.is_empty() && one == other
}

/// `My-Shop_web` becomes `myshop`. A name that is nothing but endings keeps its first word.
fn stem(name: &str) -> String {
    let lower = name.to_lowercase();
    let mut words: Vec<&str> = lower.split(['-', '_', ' ', '.']).filter(|word| !word.is_empty()).collect();
    while words.len() > 1 && words.last().is_some_and(|word| ENDINGS.contains(word)) {
        words.pop();
    }
    words.concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::ingest::Provider;

    fn list(provider: Provider, names: &[&str]) -> List {
        let project = |name: &&str| Project {
            choice_id: format!("{provider:?} {name}"),
            provider_id: (*name).to_owned(),
            name: (*name).to_owned(),
            region: None,
            organization: None,
            is_paused: false,
        };
        List { provider, projects: names.iter().map(project).collect(), is_complete: true, missing: Vec::new(), given: Vec::new(), tried_in: None }
    }

    fn pair(vercel: &[&str], supabase: &[&str]) -> Option<(Option<String>, Option<String>)> {
        let (vercel, supabase) = (list(Provider::Vercel, vercel), list(Provider::Supabase, supabase));
        suggest(&[&vercel], &[&supabase]).map(|found| (found.vercel, found.supabase))
    }

    #[test]
    fn suggests_the_only_pair_with_the_same_name() {
        for (one, other) in [("shop", "Shop"), ("my-shop", "my_shop"), ("my-shop-web", "My Shop DB"), ("shop-app-prod", "shop"), ("web", "web")] {
            let found = (Some(format!("Vercel {one}")), Some(format!("Supabase {other}")));
            assert_eq!(pair(&["blog", one], &[other, "other"]), Some(found), "{one} {other}");
        }
    }

    #[test]
    fn says_nothing_when_no_pair_or_more_than_one_fits() {
        for (vercel, supabase) in [
            (&["shop"][..], &["blog"][..]),
            (&["shop", "shop-web"], &["shop"]),
            (&["shop"], &["shop-dev", "shop-prod"]),
            (&["shop", "blog"], &["shop", "blog"]),
            (&["web"], &["db"]),
            (&["-"], &["_"]),
            (&["shop"], &[]),
            (&[], &[]),
        ] {
            assert_eq!(pair(vercel, supabase), None, "{vercel:?} {supabase:?}");
        }
    }

    #[test]
    fn a_list_with_an_unknown_rest_gives_no_suggestion() {
        let part = List { is_complete: false, ..list(Provider::Vercel, &["shop"]) };
        assert_eq!(suggest(&[&part], &[&list(Provider::Supabase, &["shop"])]), None);
        assert_eq!(suggest(&[&part], &[]), None);
    }

    #[test]
    fn whoever_connected_one_provider_with_one_project_has_it_chosen() {
        let shop = list(Provider::Supabase, &["shop"]);
        let found = suggest(&[], &[&shop]).unwrap();
        assert_eq!((found.vercel, found.supabase.as_deref(), found.why), (None, Some("Supabase shop"), SuggestionWhy::OnlyOne));
        assert_eq!(suggest(&[], &[&list(Provider::Supabase, &["shop", "blog"])]), None);
    }
}

//! Links to the outside. Only the addresses of 05-security.md chapter 5 open, and only in the default browser.

use tauri::Url;

use crate::contracts::ipc::AppError;
use crate::errors;

/// Hosts and the first parts of their paths: official docs, dashboards and status pages. An empty part allows the whole host.
const ALLOWED: [(&str, &[&str]); 5] = [
    ("supabase.com", &["/docs", "/dashboard"]),
    ("vercel.com", &["/docs", "/dashboard"]),
    ("www.postgresql.org", &["/docs"]),
    ("status.supabase.com", &[""]),
    ("www.vercel-status.com", &[""]),
];
/// The page where a person makes a key for Vercel. Exactly this one: what else lies beside it belongs to teams and people.
/// The one of Supabase is under `/dashboard`.
const EXACT: [&str; 1] = ["https://vercel.com/account/settings/tokens"];
const LONGEST: usize = 2048;

/// Opens the address as it was understood here, not as it was written, so that the browser cannot read it differently.
pub fn open(text: &str) -> Result<(), AppError> {
    let Some(url) = allowed(text) else {
        log::warn!("did not open a link that is not on the allow list");
        return Err(errors::invalid_input());
    };
    open::that_detached(url.as_str()).map_err(|error| {
        log::error!("could not open a link in the browser: {error}");
        errors::internal()
    })
}

fn allowed(text: &str) -> Option<Url> {
    if text.len() > LONGEST {
        return None;
    }
    if EXACT.contains(&text) {
        return Url::parse(text).ok();
    }
    let url = Url::parse(text).ok()?;
    let is_plain = url.scheme() == "https" && url.username().is_empty() && url.password().is_none() && url.port().is_none();
    let (_, parts) = ALLOWED.iter().find(|(host, _)| url.host_str() == Some(host))?;
    (is_plain && parts.iter().any(|part| is_under(url.path(), part))).then_some(url)
}

/// `/docs` allows `/docs` and `/docs/a`, not `/docs-old`. A hidden slash could lead out of the part again once the server reads it.
fn is_under(path: &str, part: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    let hides_a_slash = lower.contains("%2f") || lower.contains("%5c");
    !hides_a_slash && path.strip_prefix(part).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contracts::ipc::ErrorCode;
    use crate::demo;

    fn opened(text: &str) -> Option<String> {
        allowed(text).map(|url| url.to_string())
    }

    #[test]
    fn opens_official_docs_dashboards_and_status_pages() {
        for url in [
            "https://supabase.com/docs/guides/api#tables",
            "https://supabase.com/dashboard/project/_/logs?s=1",
            "https://vercel.com/docs",
            "https://vercel.com/dashboard",
            "https://www.postgresql.org/docs/current/errcodes-appendix.html",
            "https://status.supabase.com/",
            "https://www.vercel-status.com/incidents/1",
        ] {
            assert_eq!(opened(url).as_deref(), Some(url));
        }
    }

    #[test]
    fn opens_the_two_pages_where_a_person_makes_a_key_and_nothing_beside_them() {
        for url in ["https://vercel.com/account/settings/tokens", "https://supabase.com/dashboard/account/tokens"] {
            assert_eq!(opened(url).as_deref(), Some(url));
        }
        for url in [
            "https://vercel.com/account",
            "https://vercel.com/account/",
            "https://vercel.com/account/settings/tokens/",
            "https://vercel.com/account/settings/tokens/new",
            "https://vercel.com/account/settings/tokens?next=https://evil.example",
            "https://vercel.com/account/settings/tokens#a",
            "http://vercel.com/account/settings/tokens",
            "https://user@vercel.com/account/settings/tokens",
        ] {
            assert_eq!(opened(url), None, "{url}");
        }
    }

    #[test]
    fn every_link_of_every_scene_opens() {
        let urls: Vec<String> = demo::tests::scenes()
            .iter()
            .flat_map(|scene| &scene.steps)
            .flat_map(|step| {
                let docs = step.expected.findings.iter().flat_map(|finding| finding.docs.iter().map(|doc| doc.url.clone()));
                docs.chain(step.expected.details.iter().filter_map(|detail| detail.console_url.clone())).collect::<Vec<_>>()
            })
            .collect();
        assert!(!urls.is_empty());
        for url in urls {
            assert!(allowed(&url).is_some(), "{url}");
        }
    }

    #[test]
    fn refuses_everything_that_only_looks_like_them() {
        for url in [
            "",
            "supabase.com/docs/",
            "http://supabase.com/docs/",
            "file:///C:/Windows/System32/calc.exe",
            "javascript:alert(1)",
            "https://supabase.com.evil.example/docs/",
            "https://evil.example/https://supabase.com/docs/",
            "https://evil.example/?https://supabase.com/docs/",
            "https://evilsupabase.com/docs/",
            "https://docs.supabase.com/docs/",
            "https://supabase.com./docs/",
            "https://supabase.com@evil.example/docs/",
            "https://user@supabase.com/docs/",
            "https://user:secret@supabase.com/docs/",
            "https://:secret@supabase.com/docs/",
            "https://supabase.com:8443/docs/",
            "https://supabase.com/",
            "https://supabase.com/docs-old/",
            "https://supabase.com/docsevil",
            "https://supabase.com/docs/../blog",
            "https://supabase.com/docs/%2e%2e/blog",
            "https://supabase.com/docs/..%2f..%2Fblog",
            "https://supabase.com/docs\\..\\..\\blog",
            "https://supabase.com/docs/%5c..",
            "https://supabase.com/DOCS/",
            "https://vercel.com/some-team",
            "https://vercel.com/api/x",
            "https://postgresql.org/docs/",
            "https://\u{0455}upabase.com/docs/",
        ] {
            assert_eq!(opened(url), None, "{url}");
        }
        assert_eq!(opened(&format!("https://supabase.com/docs/{}", "a".repeat(LONGEST))), None);
        assert_eq!(open("https://evil.example/").unwrap_err().code, ErrorCode::InvalidInput);
    }

    #[test]
    fn opens_what_was_understood_not_what_was_written() {
        assert_eq!(opened(" https://SUPABASE.com:443/docs/a b\"&calc\n").as_deref(), Some("https://supabase.com/docs/a%20b%22&calc"));
    }
}

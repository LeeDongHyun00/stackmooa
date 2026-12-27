//! Where a request goes. The hosts stand here and nowhere else; a collector file can only name one of them.

use std::collections::BTreeMap;

use reqwest::Url;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::budget::{NoPass, Share};
use crate::contracts::collectors::{Collector, CollectorRequest, HostRef};

use super::NoClient;

const SUPABASE_API: &str = "https://api.supabase.com";
const VERCEL_API: &str = "https://api.vercel.com";
const SUPABASE_STATUS: &str = "https://status.supabase.com";
const VERCEL_STATUS: &str = "https://www.vercel-status.com";

const LOGS_PATH: &str = "/v1/projects/{ref}/analytics/endpoints/logs";
const STATUS_PATH: &str = "/api/v2/status.json";
/// Every path a collector file may ask for, exactly as it is written there. A list of forbidden words would always miss one:
/// `/v1/branches/{ref}` or `/database/password` name no secret and still give one away. A test keeps the list equal to the files.
pub const PATHS: &[(Host, &str)] = &[
    (Host::SupabaseApi, "/v1/organizations/{organization}"),
    (Host::SupabaseApi, "/v1/projects"),
    (Host::SupabaseApi, "/v1/projects/{ref}"),
    (Host::SupabaseApi, "/v1/projects/{ref}/advisors/security"),
    (Host::SupabaseApi, "/v1/projects/{ref}/analytics/endpoints/functions.combined-stats"),
    (Host::SupabaseApi, "/v1/projects/{ref}/analytics/endpoints/usage.api-counts"),
    (Host::SupabaseApi, "/v1/projects/{ref}/analytics/metrics"),
    (Host::SupabaseApi, "/v1/projects/{ref}/config/disk/util"),
    (Host::SupabaseApi, "/v1/projects/{ref}/database/backups"),
    (Host::SupabaseApi, "/v1/projects/{ref}/functions"),
    (Host::SupabaseApi, "/v1/projects/{ref}/health"),
    (Host::SupabaseApi, "/v1/projects/{ref}/readonly"),
    (Host::VercelApi, "/v10/projects"),
    (Host::VercelApi, "/v13/deployments/{deploymentId}"),
    (Host::VercelApi, "/v5/user/tokens/current"),
    (Host::VercelApi, "/v7/deployments"),
    (Host::VercelApi, "/v9/projects/{projectId}"),
    (Host::VercelApi, "/v9/projects/{projectId}/domains"),
    (Host::SupabaseStatus, "/api/v2/components.json"),
    (Host::SupabaseStatus, "/api/v2/incidents.json"),
    (Host::VercelStatus, "/api/v2/summary.json"),
];
/// The length of a cell when the collector file doesn't say
const USUAL_STEP_SEC: u32 = 60;
const LONGEST_VALUE: usize = 128;

/// Values for the places in curly brackets, by name: `ref`, `projectId`, …
pub type Values = BTreeMap<String, String>;

/// The time a log question is about, in UTC milliseconds
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start_ms: i64,
    pub end_ms: i64,
}

/// Nothing was sent. These are mistakes in the app or in a collector file, never answers of a provider.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("this client doesn't send to this host, or not with this token")]
    WrongHost,
    #[error("this client can't make this kind of request")]
    WrongKind,
    #[error("the path or the query in the collector file is not allowed")]
    WrongPath,
    /// The limits count per project. Without its id the same question would be counted in two places.
    #[error("a question about one project needs our id of the project")]
    NoProject,
    #[error("no value for {0}")]
    MissingValue(String),
    #[error("the value for {0} has the wrong shape")]
    BadValue(String),
    #[error("a log question needs a span, and not a longer one than the collector file allows")]
    BadSpan,
    #[error("this collector can't fill up the past")]
    NoBackfill,
    #[error("a header can't hold this token")]
    BadToken,
    #[error(transparent)]
    NoPass(#[from] NoPass),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Host {
    SupabaseApi,
    VercelApi,
    SupabaseStatus,
    VercelStatus,
}

impl Host {
    /// `None` for the person's own site, which gets a client of its own later.
    pub fn of(request: &CollectorRequest) -> Option<Self> {
        match request {
            CollectorRequest::Http { host, .. } => match host {
                HostRef::SupabaseApi => Some(Self::SupabaseApi),
                HostRef::VercelApi => Some(Self::VercelApi),
                HostRef::SupabaseStatus => Some(Self::SupabaseStatus),
                HostRef::VercelStatus => Some(Self::VercelStatus),
                HostRef::OwnSite => None,
            },
            CollectorRequest::Logs { .. } => Some(Self::SupabaseApi),
            CollectorRequest::Stream { .. } => Some(Self::VercelApi),
            CollectorRequest::Control { .. } => Some(Self::SupabaseStatus),
            CollectorRequest::Probe { .. } => None,
        }
    }
}

/// The addresses of the four hosts
pub struct Bases {
    supabase_api: Url,
    vercel_api: Url,
    supabase_status: Url,
    vercel_status: Url,
}

impl Bases {
    pub fn real() -> Result<Self, NoClient> {
        Self::parse([SUPABASE_API, VERCEL_API, SUPABASE_STATUS, VERCEL_STATUS])
    }

    #[cfg(test)]
    pub fn for_tests(bases: [&str; 4]) -> Self {
        Self::parse(bases).unwrap()
    }

    fn parse(bases: [&str; 4]) -> Result<Self, NoClient> {
        let [supabase_api, vercel_api, supabase_status, vercel_status] = bases.map(|base| Url::parse(base).map_err(|_| NoClient));
        Ok(Self { supabase_api: supabase_api?, vercel_api: vercel_api?, supabase_status: supabase_status?, vercel_status: vercel_status? })
    }

    fn of(&self, host: Host) -> &Url {
        match host {
            Host::SupabaseApi => &self.supabase_api,
            Host::VercelApi => &self.vercel_api,
            Host::SupabaseStatus => &self.supabase_status,
            Host::VercelStatus => &self.vercel_status,
        }
    }
}

/// An address on one of our hosts. There is no other way to make one.
pub struct Address {
    host: Host,
    url: Url,
}

impl Address {
    pub fn host(&self) -> Host {
        self.host
    }

    pub fn url(&self) -> &Url {
        &self.url
    }

    /// The status page of a provider, for asking whether the internet works. It is small, and any answer will do.
    pub fn status_page(bases: &Bases, host: Host) -> Result<Self, Refusal> {
        on(bases, host, STATUS_PATH, &Values::new(), &[])
    }

    pub fn of(bases: &Bases, host: Host, collector: &Collector, values: &Values, share: Share, span: Option<Span>) -> Result<Self, Refusal> {
        let backfill = match (share, &collector.backfill) {
            (Share::Backfill, None) => return Err(Refusal::NoBackfill),
            (Share::Backfill, backfill) => backfill.as_ref(),
            _ => None,
        };
        match &collector.request {
            CollectorRequest::Http { path, query, .. } => {
                if !PATHS.contains(&(host, path.as_str())) {
                    return Err(Refusal::WrongPath);
                }
                let mut pairs = query.clone().unwrap_or_default();
                pairs.extend(backfill.and_then(|backfill| backfill.query.clone()).unwrap_or_default());
                let filled = pairs.into_iter().map(|(name, value)| Ok((name, fill(&value, values)?))).collect::<Result<Vec<_>, Refusal>>()?;
                on(bases, host, path, values, &filled)
            }
            CollectorRequest::Logs { sql, max_span_sec, .. } => {
                let step_sec = backfill.map_or(collector.step_sec.unwrap_or(USUAL_STEP_SEC), |backfill| backfill.step_sec);
                let span = span.filter(|span| is_allowed(*span, *max_span_sec)).ok_or(Refusal::BadSpan)?;
                let question = [
                    ("sql".to_owned(), sql.replace("{step}", &step_sec.to_string())),
                    ("iso_timestamp_start".to_owned(), iso(span.start_ms)?),
                    ("iso_timestamp_end".to_owned(), iso(span.end_ms)?),
                ];
                on(bases, host, LOGS_PATH, values, &question)
            }
            CollectorRequest::Stream { .. } | CollectorRequest::Probe { .. } | CollectorRequest::Control { .. } => Err(Refusal::WrongKind),
        }
    }
}

fn is_allowed(span: Span, max_sec: u32) -> bool {
    span.end_ms.checked_sub(span.start_ms).is_some_and(|length_ms| length_ms > 0 && length_ms <= i64::from(max_sec) * 1000)
}

fn iso(ms: i64) -> Result<String, Refusal> {
    let at = OffsetDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000).map_err(|_| Refusal::BadSpan)?;
    at.format(&Rfc3339).map_err(|_| Refusal::BadSpan)
}

/// Whether the question is about one Supabase project
pub fn is_about_project(request: &CollectorRequest) -> bool {
    match request {
        CollectorRequest::Http { path, .. } => path.contains("{ref}"),
        CollectorRequest::Logs { .. } => true,
        _ => false,
    }
}

/// Only a path and a query are added, piece by piece and encoded, so nothing in them can change the host.
fn on(bases: &Bases, host: Host, path: &str, values: &Values, query: &[(String, String)]) -> Result<Address, Refusal> {
    let segments = path.strip_prefix('/').ok_or(Refusal::WrongPath)?.split('/');
    let segments = segments.map(|segment| fill(segment, values)).collect::<Result<Vec<_>, _>>()?;
    let mut url = bases.of(host).clone();
    url.path_segments_mut().map_err(|()| Refusal::WrongPath)?.clear().extend(segments);
    if !query.is_empty() {
        url.query_pairs_mut().extend_pairs(query);
    }
    // Holds by the way it is built. This keeps it true when somebody changes that.
    if url.origin() != bases.of(host).origin() {
        return Err(Refusal::WrongPath);
    }
    Ok(Address { host, url })
}

/// A whole `{name}` becomes its value. Other text stays as it is, but may not hold brackets.
fn fill(text: &str, values: &Values) -> Result<String, Refusal> {
    let Some(name) = text.strip_prefix('{').and_then(|rest| rest.strip_suffix('}')) else {
        return if text.contains(['{', '}']) { Err(Refusal::WrongPath) } else { Ok(text.to_owned()) };
    };
    let value = values.get(name).ok_or_else(|| Refusal::MissingValue(name.to_owned()))?;
    if fits(name, value) { Ok(value.clone()) } else { Err(Refusal::BadValue(name.to_owned())) }
}

fn fits(name: &str, value: &str) -> bool {
    match name {
        "ref" => value.len() == 20 && value.bytes().all(|byte| byte.is_ascii_lowercase()),
        "functionId" => is_uuid(value),
        _ => (1..=LONGEST_VALUE).contains(&value.len()) && value.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')),
    }
}

fn is_uuid(value: &str) -> bool {
    let groups: Vec<&str> = value.split('-').collect();
    groups.iter().map(|group| group.len()).eq([8, 4, 4, 4, 12]) && groups.iter().all(|group| group.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

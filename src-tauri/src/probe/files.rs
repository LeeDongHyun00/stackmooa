//! Files that should never be open to everybody. A status of 200 proves nothing, because many sites answer every address with the
//! same page. So the beginning of each file is compared with what a file of its kind begins with, and then wiped.

use std::sync::OnceLock;

use regex::bytes::Regex;

use super::site::is_blocked;
use super::wire::{Reply, Stop};
use crate::contracts::common::StatusReason;

/// Enough to tell what it is. No more is asked for, and what a server sends beyond is dropped unread.
pub const MOST_BYTES: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Env,
    GitHead,
    GitConfig,
    DsStore,
    Sql,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct File {
    pub path: &'static str,
    /// What the problem is grouped by
    pub group: &'static str,
    kind: Kind,
}

pub const FILES: [File; 7] = [
    File { path: "/.env", group: "env", kind: Kind::Env },
    File { path: "/.env.local", group: "env", kind: Kind::Env },
    File { path: "/.env.production", group: "env", kind: Kind::Env },
    File { path: "/.git/HEAD", group: "git", kind: Kind::GitHead },
    File { path: "/.git/config", group: "git", kind: Kind::GitConfig },
    File { path: "/.DS_Store", group: "ds_store", kind: Kind::DsStore },
    File { path: "/backup.sql", group: "sql_dump", kind: Kind::Sql },
];

/// Whether a site can be asked at all: what it says about a file that surely isn't there
pub fn can_tell(nothing: Result<&Reply, Stop>) -> Result<(), StatusReason> {
    let reply = nothing.map_err(why_not)?;
    match reply.status {
        _ if is_blocked(reply) => Err(StatusReason::SiteBlocksProbe),
        200..300 | 404 | 410 | 400 => Ok(()),
        500.. => Err(StatusReason::ProviderError),
        // It sends everybody somewhere else, or answers in a way that says nothing about files.
        _ => Err(StatusReason::SiteBlocksProbe),
    }
}

/// `nothing`: the answer about a file that surely isn't there
pub fn is_open(file: &File, reply: Result<&Reply, Stop>, nothing: &Reply) -> Result<bool, StatusReason> {
    let reply = reply.map_err(why_not)?;
    // Too many questions, or a riddle a browser would solve. A plain no is an answer: nobody gets the file.
    if [407, 429].contains(&reply.status) || (reply.is_mitigated && !reply.is_denied) {
        return Err(StatusReason::SiteBlocksProbe);
    }
    if reply.status >= 500 {
        return Err(StatusReason::ProviderError);
    }
    if !(200..300).contains(&reply.status) {
        return Ok(false);
    }
    if reply.is_packed {
        return Err(StatusReason::SiteBlocksProbe);
    }
    let is_the_same = nothing.status == reply.status && *nothing.body == *reply.body;
    if !is_the_same && file.kind.begins(&reply.body) {
        return Ok(true);
    }
    // Broken off before anything could be seen
    if reply.body.len() < MOST_BYTES && !reply.is_whole { Err(StatusReason::Timeout) } else { Ok(false) }
}

fn why_not(stop: Stop) -> StatusReason {
    match stop {
        Stop::Fenced => StatusReason::BlockedOnTheWay,
        Stop::Garbled => StatusReason::SiteBlocksProbe,
        _ => StatusReason::Timeout,
    }
}

impl Kind {
    fn begins(self, body: &[u8]) -> bool {
        let body = body.strip_prefix(b"\xef\xbb\xbf").unwrap_or(body);
        let is_page = body.trim_ascii_start().first() == Some(&b'<');
        match self {
            Self::DsStore => body.starts_with(b"\0\0\0\x01Bud1"),
            _ if is_page => false,
            Self::Env => first_line(body).is_some_and(|line| pattern(self).is_some_and(|one| one.is_match(line))),
            Self::GitHead | Self::GitConfig | Self::Sql => pattern(self).is_some_and(|one| one.is_match(body)),
        }
    }
}

/// The first line that says something
fn first_line(body: &[u8]) -> Option<&[u8]> {
    body.split(|byte| *byte == b'\n').map(<[u8]>::trim_ascii).find(|line| !line.is_empty() && !line.starts_with(b"#"))
}

fn pattern(kind: Kind) -> Option<&'static Regex> {
    static ENV: OnceLock<Option<Regex>> = OnceLock::new();
    static HEAD: OnceLock<Option<Regex>> = OnceLock::new();
    static CONFIG: OnceLock<Option<Regex>> = OnceLock::new();
    static SQL: OnceLock<Option<Regex>> = OnceLock::new();
    let (place, text) = match kind {
        Kind::Env => (&ENV, r"^(export\s+)?[A-Za-z_][A-Za-z0-9_.]*\s*="),
        // A branch, or a commit without one
        Kind::GitHead => (&HEAD, r"^(ref: refs/|[0-9a-f]{40}\s*$)"),
        Kind::GitConfig => (&CONFIG, r"(?m)^\s*\[core\]"),
        Kind::Sql => (&SQL, r"(?i)(CREATE TABLE|INSERT INTO|PostgreSQL database dump|MySQL dump)"),
        Kind::DsStore => return None,
    };
    // A test tries each of them.
    place.get_or_init(|| Regex::new(text).ok()).as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;
    use secrecy::zeroize::Zeroizing;

    fn reply(status: u16, body: &[u8]) -> Reply {
        let body = Zeroizing::new(body.to_vec());
        Reply {
            status,
            is_mitigated: false,
            is_denied: false,
            is_from_proxy: false,
            is_from_vercel: true,
            location: None,
            is_packed: false,
            body,
            is_whole: true,
            retry_after: None,
            date: None,
        }
    }

    fn file(path: &str) -> &'static File {
        FILES.iter().find(|file| file.path == path).unwrap()
    }

    const PAGE: &[u8] = b"<!doctype html><script>\nAPI_KEY = 1\nref: refs/\n[core]\nCREATE TABLE</script>";

    #[test]
    fn every_kind_is_recognised_by_its_beginning() {
        let missing = reply(404, b"not found");
        let samples: [(&str, &[u8]); 9] = [
            ("/.env", b"# made up\n\nMADE_UP=1\n"),
            ("/.env.local", b"\xef\xbb\xbfexport made_up = \"x\"\r\n"),
            ("/.env.production", b"A=1"),
            ("/.git/HEAD", b"ref: refs/heads/main\n"),
            ("/.git/HEAD", b"0123456789abcdef0123456789abcdef01234567\n"),
            ("/.git/config", b"[core]\n\tbare = false\n"),
            ("/.DS_Store", b"\0\0\0\x01Bud1\0\0"),
            ("/backup.sql", b"-- PostgreSQL database dump\n"),
            ("/backup.sql", b"create table a (id int);"),
        ];
        for (path, body) in samples {
            assert_eq!(is_open(file(path), Ok(&reply(200, body)), &missing), Ok(true), "{path}");
            assert_eq!(is_open(file(path), Ok(&reply(404, body)), &missing), Ok(false), "{path}");
        }
        for file in &FILES {
            for body in [PAGE, b"", b"not found", b"{\"error\":\"no\"}"] {
                assert_eq!(is_open(file, Ok(&reply(200, body)), &missing), Ok(false), "{}", file.path);
            }
        }
    }

    #[test]
    fn the_page_for_everything_is_no_file() {
        let same = b"A=1";
        assert_eq!(is_open(file("/.env"), Ok(&reply(200, same)), &reply(200, same)), Ok(false));
        assert_eq!(is_open(file("/.env"), Ok(&reply(200, b"B=1")), &reply(200, same)), Ok(true));
    }

    #[test]
    fn what_could_not_be_seen_is_not_called_closed() {
        let missing = reply(404, b"");
        let env = |reply: Result<&Reply, Stop>| is_open(file("/.env"), reply, &missing);
        assert_eq!(env(Err(Stop::Timeout)), Err(StatusReason::Timeout));
        assert_eq!(env(Err(Stop::Fenced)), Err(StatusReason::BlockedOnTheWay));
        assert_eq!(env(Ok(&reply(429, b""))), Err(StatusReason::SiteBlocksProbe));
        assert_eq!(env(Ok(&reply(503, b""))), Err(StatusReason::ProviderError));
        assert_eq!(env(Ok(&Reply { is_mitigated: true, ..reply(200, b"") })), Err(StatusReason::SiteBlocksProbe));
        assert_eq!(env(Ok(&Reply { is_packed: true, ..reply(200, b"x") })), Err(StatusReason::SiteBlocksProbe));
        assert_eq!(env(Ok(&Reply { is_whole: false, ..reply(200, b"") })), Err(StatusReason::Timeout));
        assert_eq!(env(Ok(&reply(403, b""))), Ok(false), "nobody gets it");
        assert_eq!(env(Ok(&Reply { is_mitigated: true, ..reply(403, b"") })), Err(StatusReason::SiteBlocksProbe), "a browser may get it");
        assert_eq!(env(Ok(&Reply { is_mitigated: true, is_denied: true, ..reply(403, b"") })), Ok(false));
        for (status, answer) in [(200, true), (404, true), (307, false), (403, false), (429, false), (500, false)] {
            assert_eq!(can_tell(Ok(&reply(status, b""))).is_ok(), answer, "{status}");
        }
        assert!(can_tell(Err(Stop::Connect)).is_err() && can_tell(Ok(&Reply { is_mitigated: true, ..missing })).is_err());
    }
}

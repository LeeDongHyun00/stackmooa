use std::fmt;

use super::SecretError;
use crate::contracts::ingest::Provider;

const APP: &str = "StackMooa";
const ID_BYTES: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretKind {
    Supabase,
    Vercel,
    Discord,
    Slack,
    Ai,
}

impl SecretKind {
    const ALL: [Self; 5] = [Self::Supabase, Self::Vercel, Self::Discord, Self::Slack, Self::Ai];

    fn as_str(self) -> &'static str {
        match self {
            Self::Supabase => "supabase",
            Self::Vercel => "vercel",
            Self::Discord => "discord",
            Self::Slack => "slack",
            Self::Ai => "ai",
        }
    }
}

impl From<Provider> for SecretKind {
    fn from(provider: Provider) -> Self {
        match provider {
            Provider::Supabase => Self::Supabase,
            Provider::Vercel => Self::Vercel,
        }
    }
}

/// What the names of all entries of one app share: `StackMooa/<app identifier>`. An app with another identifier
/// has another database, so its entries must stay apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owner(String);

impl Owner {
    /// The identifier becomes part of a search pattern and of a path, so only the characters an identifier may have pass.
    pub fn new(identifier: &str) -> Result<Self, SecretError> {
        let is_plain = |letter: char| letter.is_ascii_alphanumeric() || ".-".contains(letter);
        if identifier.is_empty() || !identifier.chars().all(is_plain) {
            return Err(SecretError::Internal("the app identifier can't be part of a name"));
        }
        Ok(Self(format!("{APP}/{identifier}")))
    }
}

impl fmt::Display for Owner {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

/// `StackMooa/<app identifier>/<kind>/<random id>`. Says nothing about the project or the account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Name {
    pub owner: Owner,
    pub kind: SecretKind,
    id: String,
}

impl Name {
    pub fn new(owner: &Owner, kind: SecretKind) -> Result<Self, SecretError> {
        Ok(Self { owner: owner.clone(), kind, id: random_id()? })
    }

    /// `None` for everything that isn't exactly a name of this owner.
    pub fn parse(owner: &Owner, text: &str) -> Option<Self> {
        let (kind, id) = text.strip_prefix(&owner.0)?.strip_prefix('/')?.split_once('/')?;
        let kind = SecretKind::ALL.into_iter().find(|known| known.as_str() == kind)?;
        let is_id = id.len() == ID_BYTES * 2 && id.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
        is_id.then(|| Self { owner: owner.clone(), kind, id: id.to_owned() })
    }

    /// Enough to find the entry. The app log takes a whole id for a token and hides it.
    pub fn short(&self) -> String {
        const ENOUGH: usize = 8;
        format!("{}/{}…", self.kind.as_str(), self.id.get(..ENOUGH).unwrap_or(&self.id))
    }

    /// The part after the owner. macOS keeps the two in separate fields.
    #[cfg(target_os = "macos")]
    pub fn account(&self) -> String {
        format!("{}/{}", self.kind.as_str(), self.id)
    }
}

impl fmt::Display for Name {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}/{}/{}", self.owner, self.kind.as_str(), self.id)
    }
}

pub fn random_id() -> Result<String, SecretError> {
    let mut bytes = [0; ID_BYTES];
    getrandom::fill(&mut bytes).map_err(|_| SecretError::Internal("the system gave no random numbers"))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

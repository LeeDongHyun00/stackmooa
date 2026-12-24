//! Reading from Supabase and Vercel with the person's token

use secrecy::SecretString;

use crate::budget::{Owner, Place};
use crate::contracts::collectors::CollectorAuth;

use super::address::{Host, Refusal};
use super::http::Bearer;
use super::run::{Answer, Call, Failure, Runner};

/// A token and the provider it belongs to
#[derive(Clone, Copy)]
pub enum Token<'a> {
    Supabase(&'a SecretString),
    Vercel(&'a SecretString),
}

/// Whose request it is, in our own ids. The limits count by these.
#[derive(Debug, Clone, Copy)]
pub struct Caller<'a> {
    pub connection: &'a str,
    /// Supabase counts per project. `None` where the question is not about one.
    pub project: Option<&'a str>,
}

pub struct ProviderClient(Runner);

impl ProviderClient {
    pub(super) fn new(runner: Runner) -> Self {
        Self(runner)
    }

    /// Asks, and up to twice more when that can help. Dropping the future ends it.
    pub async fn get(&self, call: &Call<'_>, caller: Caller<'_>, token: Token<'_>) -> Result<Answer, Failure> {
        // One host per token. What the file says has to agree with it.
        let (host, auth, secret) = match token {
            Token::Supabase(secret) => (Host::SupabaseApi, CollectorAuth::SupabaseToken, secret),
            Token::Vercel(secret) => (Host::VercelApi, CollectorAuth::VercelToken, secret),
        };
        if Host::of(&call.collector.request) != Some(host) || call.collector.auth != auth {
            return Err(Refusal::WrongHost.into());
        }
        let bearer = Bearer::new(host, secret).ok_or(Refusal::BadToken)?;
        let connection = caller.connection.to_owned();
        let owner = match (host, caller.project) {
            (Host::SupabaseApi, Some(project)) => Owner::Project { connection, project: project.to_owned() },
            _ => Owner::Connection(connection),
        };
        let place = Place { budget: call.collector.budget.clone(), owner };
        self.0.run(call, host, &place, Some(&bearer)).await
    }
}

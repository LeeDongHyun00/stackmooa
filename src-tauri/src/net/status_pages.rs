//! Reading the public status pages. There is no way to hand a token to this client.

use crate::budget::{Owner, Place};
use crate::contracts::collectors::CollectorAuth;

use super::address::{Host, Refusal};
use super::run::{Answer, Call, Failure, Runner};

pub struct StatusPages(Runner);

impl StatusPages {
    pub(super) fn new(runner: Runner) -> Self {
        Self(runner)
    }

    pub async fn get(&self, call: &Call<'_>) -> Result<Answer, Failure> {
        let host = Host::of(&call.collector.request).filter(|host| matches!(host, Host::SupabaseStatus | Host::VercelStatus));
        let host = host.filter(|_| call.collector.auth == CollectorAuth::None).ok_or(Refusal::WrongHost)?;
        let place = Place { budget: call.collector.budget.clone(), owner: Owner::App };
        self.0.run(call, host, &place, None).await
    }
}

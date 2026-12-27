//! Tying the chosen projects together to one service

use std::sync::Arc;

use super::calls::Key;
use super::coverage::{self, Found};
use super::projects::{self, List, NoList, Project};
use super::{Connections, locked, new_id, pair};
use crate::contracts::common::StatusReason;
use crate::contracts::ingest::Provider;
use crate::contracts::ipc::{AppError, ErrorCode, ProjectChoice, ServiceCandidates, ServiceSummary};
use crate::errors;
use crate::redact::clean;
use crate::secrets::SecretError;
use crate::store::{NewProject, Store, StoredConnection};

const LONGEST_NAME: usize = 80;

impl Connections {
    pub async fn candidates(&self, store: &Arc<Store>, now_ms: i64) -> Result<ServiceCandidates, AppError> {
        let (mut lists, mut unread, mut first_error) = (Vec::new(), Vec::new(), None);
        for connection in store.connections()? {
            match self.list_of(store, &connection, now_ms).await {
                Ok(list) => lists.extend(list),
                Err(error) => {
                    unread.push(connection.provider);
                    first_error.get_or_insert(error);
                }
            }
        }
        // What one provider answers does not hang on the other one.
        if let (true, Some(error)) = (lists.is_empty(), first_error) {
            return Err(error);
        }
        // What was not read may hold another project, or the other half.
        let is_all_read = unread.is_empty();
        let of = |provider: Provider| lists.iter().filter(|list| list.provider == provider).collect::<Vec<_>>();
        let choices = |provider: Provider| -> Vec<ProjectChoice> { of(provider).iter().flat_map(|list| list.projects.iter().map(Project::choice)).collect() };
        Ok(ServiceCandidates {
            vercel: choices(Provider::Vercel),
            supabase: choices(Provider::Supabase),
            incomplete: lists.iter().filter(|list| !list.is_complete).map(|list| list.provider).chain(unread).collect(),
            suggestion: pair::suggest(&of(Provider::Vercel), &of(Provider::Supabase)).filter(|_| is_all_read),
        })
    }

    /// The list from the check, or a new one after a restart. An empty one is always asked for again: the person may have made a
    /// project meanwhile. So is one that was not read to its end; if nobody answers, it is still better than nothing.
    /// None if the connection is gone by now.
    async fn list_of(&self, store: &Arc<Store>, connection: &StoredConnection, now_ms: i64) -> Result<Option<List>, AppError> {
        let known = || locked(&self.lists).get(&connection.id).filter(|list| !list.projects.is_empty()).cloned();
        let before = known();
        if before.as_ref().is_some_and(|list| list.is_complete) {
            return Ok(before);
        }
        let key = self.key_of(store, connection, now_ms).await?;
        let net = self.way_out(store)?.net;
        let list = match projects::list(&net, &key, self.times.list).await {
            Ok(list) => list,
            Err(NoList::Unheard(error)) => return if before.is_some() { Ok(known()) } else { Err(error) },
            Err(NoList::Refused { reason, .. }) => {
                if reason == StatusReason::TokenInvalid && !self.refuse(store, connection, now_ms).await? {
                    return Ok(known());
                }
                return Err(refused(reason));
            }
        };
        // Meanwhile the connection may have been removed or got another key, or somebody else asked too. A list that stands
        // there counts: the window may have its names already.
        let _turn = self.changing.lock().await;
        let newest = known();
        if newest != before {
            return Ok(newest);
        }
        if !is_in_use(store, connection)? {
            return Ok(None);
        }
        let list = match &before {
            Some(old) => list.instead_of(old),
            None => list,
        };
        locked(&self.lists).insert(connection.id.clone(), list.clone());
        Ok(Some(list))
    }

    /// A key that is gone from the vault can't come back, so its connection no longer counts as working. A vault that doesn't
    /// open says nothing about the key.
    pub(super) async fn key_of(&self, store: &Store, connection: &StoredConnection, now_ms: i64) -> Result<Key, AppError> {
        let secret = match self.within_time(self.vault()?.read(&connection.secret_ref)).await {
            Ok(secret) => secret,
            Err(SecretError::NotFound) => {
                if !self.refuse(store, connection, now_ms).await? {
                    return Err(coverage::not_looked_again());
                }
                let gone = errors::say(ErrorCode::SecretStoreUnavailable, "connect.key_gone", false);
                return Err(AppError { reason: Some(StatusReason::TokenInvalid), ..gone });
            }
            Err(other) => return Err(other.into()),
        };
        Ok(Key { provider: connection.provider, secret, connection_id: connection.id.clone() })
    }

    /// The key of `connection` no longer works. False if it was swapped meanwhile: that says nothing about the new one.
    pub async fn refuse(&self, store: &Store, connection: &StoredConnection, now_ms: i64) -> Result<bool, AppError> {
        let _turn = self.changing.lock().await;
        let is_same = is_in_use(store, connection)?;
        if is_same {
            store.refuse_connection(&connection.id, now_ms)?;
        }
        Ok(is_same)
    }

    pub async fn create(&self, store: &Store, name: &str, vercel: Option<&str>, supabase: Option<&str>, now_ms: i64) -> Result<ServiceSummary, AppError> {
        let _turn = self.changing.lock().await;
        let name = clean(name);
        let name = name.trim();
        let is_name = !name.is_empty() && name.chars().count() <= LONGEST_NAME;
        if !is_name || vercel.is_none() && supabase.is_none() {
            return Err(errors::invalid_input());
        }
        // Vercel first, so that it gets the smaller number as in the demo.
        let chosen = [(Provider::Vercel, vercel), (Provider::Supabase, supabase)].into_iter().filter_map(|(provider, id)| Some((provider, id?)));
        let projects = chosen.map(|(provider, id)| self.chosen(provider, id)).collect::<Result<Vec<_>, _>>()?;
        let service = ServiceSummary { id: new_id()?, name: name.to_owned() };
        if !store.create_service(&service, &projects, now_ms)? {
            return Err(errors::say(ErrorCode::InvalidInput, "connect.one_service", false));
        }
        for project in &projects {
            self.note_permissions(store, &project.connection_id, project.provider, now_ms);
        }
        Ok(service)
    }

    pub async fn add(&self, store: &Store, service_id: &str, choice_id: &str, now_ms: i64) -> Result<ServiceSummary, AppError> {
        let _turn = self.changing.lock().await;
        let service = store.service()?.filter(|service| service.id == service_id).ok_or_else(errors::not_found)?;
        let project = self.chosen(Provider::Vercel, choice_id).or_else(|_| self.chosen(Provider::Supabase, choice_id))?;
        if !store.add_project(service_id, &project)? {
            return Err(errors::say(ErrorCode::InvalidInput, "connect.already_connected", false));
        }
        self.note_permissions(store, &project.connection_id, project.provider, now_ms);
        Ok(service)
    }

    fn chosen(&self, provider: Provider, choice_id: &str) -> Result<NewProject, AppError> {
        let (connection_id, project) = self.choice(provider, choice_id).ok_or_else(errors::not_found)?;
        let Project { choice_id, provider_id, name, region, organization, .. } = project;
        Ok(NewProject { id: choice_id, connection_id, provider, provider_id, name, region, organization })
    }

    /// What the check said about the permissions stands at the items of the service from then on. Whatever was to be saved is saved either way.
    pub(super) fn note_permissions(&self, store: &Store, connection_id: &str, provider: Provider, now_ms: i64) {
        let Some(list) = locked(&self.lists).get(connection_id).cloned() else { return };
        let noted = store.service().map_err(AppError::from).and_then(|service| {
            let Some(service) = service else { return Ok(()) };
            let projects = store.projects(&service.id)?;
            let is_same = projects.iter().any(|one| one.connection_id.as_deref() == Some(connection_id) && one.organization == list.tried_in);
            let (missing, given) = if is_same { (list.missing, list.given) } else { Default::default() };
            coverage::note(store, &service.id, provider, &Found { missing, given, is_new_key: true }, now_ms)
        });
        if let Err(error) = noted {
            log::warn!("the permissions could not be noted: {}", error.message.key);
        }
    }
}

/// Whether this connection still has this key. Its state may have changed.
pub(super) fn is_in_use(store: &Store, connection: &StoredConnection) -> Result<bool, AppError> {
    Ok(store.connections()?.iter().any(|one| one.id == connection.id && one.secret_ref == connection.secret_ref))
}

pub(super) fn refused(reason: StatusReason) -> AppError {
    AppError { reason: Some(reason), ..errors::say(ErrorCode::ProviderRefused, "error.provider_refused", false) }
}

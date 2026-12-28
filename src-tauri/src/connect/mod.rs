//! Connecting an account: checking a key, keeping it, choosing the project, and what this key lets the app watch.
//!
//! The way of a key: `check` asks the provider with it and holds it for ten minutes, `keys` puts it into the vault and
//! writes its row, `services` ties the chosen projects together. Nothing here says how the service is doing.

mod calls;
mod check;
mod coverage;
mod house;
mod keys;
mod pair;
mod projects;
mod reading;
mod services;
mod settings;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use crate::budget::{Gate, Limits, Snapshot, SystemClock, Table};
use crate::contracts::ingest::Provider;
use crate::contracts::ipc::AppError;
use crate::errors;
use crate::net::Net;
use crate::secrets::{Held, SecretError, Vault, random_id};
use crate::store::{Store, Stored};

#[cfg(test)]
pub use calls::collector;
pub use calls::{collectors, status_pages};
#[cfg(test)]
pub use coverage::{Found as Permissions, known_items, note as note_permissions};
pub use coverage::{blind_spots, place_of, read_by, rows as coverage_rows};
pub use house::keep_house;
pub use keys::list as connections;
use projects::List;
pub use reading::{Missed, Question, Reply};
pub use settings::{get as get_settings, set as set_settings};

/// What the limits have to remember over a restart
const BUDGET: &str = "budget.snapshot";

/// Everything about keys and projects that lives only while the app runs
pub struct Connections {
    /// The one of the app. Its entries in the vault are named after it.
    identifier: String,
    held: Held,
    /// What was found out about a held key, by its `checkId`
    checked: Mutex<HashMap<String, Checked>>,
    /// The projects of a saved key, by the id of its connection
    lists: Mutex<HashMap<String, List>>,
    vault: Mutex<Option<Arc<Vault>>>,
    way_out: Mutex<Option<WayOut>>,
    /// Saving, swapping and removing go one after the other, however quickly somebody presses.
    changing: tokio::sync::Mutex<()>,
    /// "Look again" found a permission that was missing, and the loop has not heard of it yet.
    is_permission_given: AtomicBool,
    times: Times,
}

/// How long a person waits at most
#[derive(Clone, Copy)]
struct Times {
    list: Duration,
    permissions: Duration,
    vault: Duration,
}

const TIMES: Times = Times { list: Duration::from_secs(40), permissions: Duration::from_secs(20), vault: Duration::from_secs(15) };

/// The clients and the limits they share
#[derive(Clone)]
struct WayOut {
    net: Arc<Net>,
    gate: Arc<Gate>,
}

#[derive(Debug, Clone)]
struct Checked {
    /// The limits already count by it, so the connection keeps it when it is saved.
    connection_id: String,
    list: List,
    expires_ms: Option<i64>,
}

impl Connections {
    pub fn new(identifier: &str) -> Self {
        Self {
            identifier: identifier.to_owned(),
            held: Held::default(),
            checked: Mutex::default(),
            lists: Mutex::default(),
            vault: Mutex::default(),
            way_out: Mutex::default(),
            changing: tokio::sync::Mutex::default(),
            is_permission_given: AtomicBool::default(),
            times: TIMES,
        }
    }

    /// Opened at the first need, and only once: a second vault would not know what the first one wrote.
    fn vault(&self) -> Result<Arc<Vault>, SecretError> {
        let mut slot = locked(&self.vault);
        if let Some(vault) = &*slot {
            return Ok(Arc::clone(vault));
        }
        let vault = Arc::new(Vault::open(&self.identifier)?);
        *slot = Some(Arc::clone(&vault));
        Ok(vault)
    }

    /// The limits of the whole app, for whoever asks something else than a provider.
    pub fn gate(&self, store: &Arc<Store>) -> Result<Arc<Gate>, AppError> {
        Ok(self.way_out(store)?.gate)
    }

    fn way_out(&self, store: &Arc<Store>) -> Result<WayOut, AppError> {
        let mut slot = locked(&self.way_out);
        if let Some(way) = &*slot {
            return Ok(way.clone());
        }
        let way = WayOut::open(store)?;
        *slot = Some(way.clone());
        Ok(way)
    }

    /// The list a choice of the window comes from, and the choice itself
    fn choice(&self, provider: Provider, choice_id: &str) -> Option<(String, projects::Project)> {
        locked(&self.lists).iter().filter(|(_, list)| list.provider == provider).find_map(|(connection, list)| {
            let project = list.projects.iter().find(|project| project.choice_id == choice_id)?;
            Some((connection.clone(), project.clone()))
        })
    }
}

impl WayOut {
    fn open(store: &Arc<Store>) -> Result<Self, AppError> {
        let table = Table::built_in().map_err(broken)?;
        let clock = Arc::new(SystemClock::new());
        let limits = match store.stored::<Snapshot>(BUDGET)? {
            Stored::Value(snapshot) => Limits::restore(table, &snapshot, crate::budget::Clock::now(&*clock)),
            Stored::Never | Stored::Unclear => Limits::new(table),
        };
        let gate = Arc::new(Gate::new(limits, clock, Box::new(remember(Arc::downgrade(store)))));
        let net = Arc::new(Net::new(Arc::clone(&gate), Arc::new(chance)).map_err(broken)?);
        Ok(Self { net, gate })
    }
}

/// Asking goes on when this can't be kept: only a restart would then count from zero.
fn remember(store: Weak<Store>) -> impl Fn(&Snapshot) + Send + Sync {
    move |snapshot| {
        if let Some(Err(error)) = store.upgrade().map(|store| store.save_setting(BUDGET, snapshot)) {
            log::warn!("the request limits could not be kept: {error}");
        }
    }
}

/// Spreads the repeats. A die that fails gives the middle.
fn chance() -> f64 {
    let mut bytes = [0; 4];
    getrandom::fill(&mut bytes).map_or(0.5, |()| f64::from(u32::from_le_bytes(bytes)) / f64::from(u32::MAX))
}

fn broken(error: impl std::error::Error) -> AppError {
    log::error!("{}", errors::reason(&error));
    errors::internal()
}

fn new_id() -> Result<String, AppError> {
    Ok(random_id()?)
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // Every change is one step, so a panic elsewhere can't leave half of it.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

//! Reading the connected accounts, again and again. Nothing here says how the service is doing; that is for the rules.
//!
//! `read` turns answers into messages of the contract, `watch` knows what is due and stores what came, and the loop below
//! carries the questions out. A project is read by this one loop only, so nothing here needs a lock.

mod coverage;
mod hands;
pub mod read;
mod spans;
#[cfg(test)]
mod tests;
mod timing;
mod watch;

use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Manager, Runtime};
use tokio::task::JoinSet;
use tokio::time::{Instant, sleep_until, timeout_at};

use crate::budget::{Clock, SystemClock};
use crate::connect::{Connections, Missed, Reply};
use crate::contracts::ipc::{ConnectionChanged, ConnectionStatus};
use crate::events;
use crate::probe::Sites;
use crate::state::AppState;
use crate::store::{Store, StoredConnection};
use crate::window;
use watch::{Order, Watch};

const EVERY: Duration = Duration::from_secs(1);
const MINUTE_MS: i64 = 60_000;
const HOUR_MS: i64 = 60 * MINUTE_MS;

type Answered = (Order, Result<Reply, Missed>);

/// Runs as long as the app.
pub async fn keep_reading<R: Runtime>(app: AppHandle<R>) {
    let Ok(store) = app.state::<AppState>().store() else {
        log::warn!("nothing is read: the data can't be opened");
        return;
    };
    let clock = SystemClock::new();
    let mut watch = Watch::new(Arc::clone(&store));
    let mut house = House::default();
    let mut sites = Sites::default();
    let mut runs = JoinSet::new();
    loop {
        let end = Instant::now() + EVERY;
        for order in watch.due(clock.now(), is_visible(&app)) {
            runs.spawn(carry_out(app.clone(), Arc::clone(&store), order));
        }
        if watch.knows_the_time(clock.now()) {
            sites.tick(&store, || app.state::<Connections>().gate(&store), watch.time(clock.now()).wall_ms);
            house.look_after(&store, watch.time(clock.now()).wall_ms, watch.is_sure_of_the_time(clock.now()));
        }
        while let Ok(Some(done)) = timeout_at(end, runs.join_next()).await {
            // It can't have panicked: what could is caught in `carry_out`.
            let Ok((order, answer)) = done else { continue };
            let now = clock.now();
            if let Some(connection) = watch.take(order, answer, now)
                && let Some(changed) = refused(&app.state::<Connections>(), &store, &connection, watch.time(now).wall_ms).await
            {
                events::send(&app, &changed);
            }
        }
        sleep_until(end).await;
    }
}

/// What the window has to hear. None if the key was swapped meanwhile, for that says nothing about the new one.
async fn refused(connections: &Connections, store: &Store, connection: &StoredConnection, now_ms: i64) -> Option<ConnectionChanged> {
    match connections.refuse(store, connection, now_ms).await {
        Ok(is_same) => is_same.then_some(ConnectionChanged { provider: connection.provider, status: ConnectionStatus::Invalid }),
        Err(error) => {
            log::warn!("a refused key could not be noted: {:?}", error.code);
            None
        }
    }
}

/// A panic on the way must not leave the collector waiting for an answer for ever.
async fn carry_out<R: Runtime>(app: AppHandle<R>, store: Arc<Store>, order: Order) -> Answered {
    let question = order.question.clone();
    let asking = tauri::async_runtime::spawn(async move { app.state::<Connections>().read(&store, &question).await });
    let answer = asking.await.unwrap_or(Err(Missed::NOT_ASKED));
    (order, answer)
}

fn is_visible<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.get_webview_window(window::LABEL).is_some_and(|window| window.is_visible().unwrap_or(true) && !window.is_minimized().unwrap_or(false))
}

/// What the records need without anybody asking
#[derive(Default)]
struct House {
    alive_ms: Option<i64>,
    tidy_ms: Option<i64>,
}

impl House {
    /// `is_sure`: tidying by a wrong clock can't be taken back, so without that it waits.
    fn look_after(&mut self, store: &Arc<Store>, now_ms: i64, is_sure: bool) {
        // Also after a clock that was set back.
        let is_due = |last: Option<i64>, pause| last.is_none_or(|last| !(0..pause).contains(&(now_ms - last)));
        if is_due(self.alive_ms, MINUTE_MS) {
            self.alive_ms = Some(now_ms);
            match store.alive(now_ms) {
                Ok(given_up) if given_up.is_empty() => {}
                Ok(given_up) => log::warn!("the disk stayed full: {} batches were given up", given_up.len()),
                Err(error) => log::warn!("the time the app was on could not be noted: {error}"),
            }
        }
        if is_sure && is_due(self.tidy_ms, HOUR_MS) {
            self.tidy_ms = Some(now_ms);
            let store = Arc::clone(store);
            tauri::async_runtime::spawn_blocking(move || {
                if let Err(error) = store.tidy(now_ms) {
                    log::warn!("old records could not be put together: {error}");
                }
            });
        }
    }
}

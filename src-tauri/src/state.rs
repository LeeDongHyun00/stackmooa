//! 앱이 켜져 있는 동안 들고 있는 것

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use crate::budget::{Clock, SystemClock};
use crate::contracts::ipc::Settings;
use crate::settings;
use crate::store::{Store, StoreError};

pub struct AppState {
    path: PathBuf,
    store: Mutex<Option<Arc<Store>>>,
}

impl AppState {
    pub fn new(path: PathBuf) -> Self {
        Self { path, store: Mutex::new(None) }
    }

    /// 열린 저장소. 열지 못했으면 부를 때마다 다시 열어 본다. 그래야 화면의 "다시 시도"가 뜻이 있다.
    pub fn store(&self) -> Result<Arc<Store>, StoreError> {
        let mut slot = self.store.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(store) = &*slot {
            return Ok(Arc::clone(store));
        }
        let store = Arc::new(Store::open(&self.path)?);
        *slot = Some(Arc::clone(&store));
        Ok(store)
    }

    #[cfg(test)]
    pub fn close(&self) {
        *self.store.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    pub fn settings(&self) -> Result<Settings, StoreError> {
        settings::load(&*self.store()?, system_locale().as_deref())
    }

    /// 저장된 뜻을 읽지 못했으면 껐을 수도 있어 거짓이다.
    pub fn wants_autostart(&self) -> bool {
        self.store().and_then(|store| settings::wants_autostart(&store)).unwrap_or(false)
    }

    /// 저장소를 열 수 없어도 트레이와 창은 떠야 한다.
    pub fn settings_or_default(&self) -> Settings {
        self.settings().unwrap_or_else(|_| settings::defaults(system_locale().as_deref()))
    }
}

/// The clock of this PC in UTC milliseconds
pub fn now_ms() -> i64 {
    SystemClock::new().now().wall_ms
}

pub fn system_locale() -> Option<String> {
    sys_locale::get_locale()
}

#[cfg(test)]
mod tests {
    use super::AppState;
    use crate::testing::TempDir;

    #[test]
    fn opens_again_after_the_broken_file_is_taken_away() {
        let dir = TempDir::new();
        let path = dir.path().join("a.db");
        std::fs::write(&path, "not a database, only some text that is long enough to look like one".repeat(20)).unwrap();
        let state = AppState::new(path.clone());

        assert!(state.settings().is_err());
        assert!(state.settings_or_default().autostart);

        std::fs::remove_file(&path).unwrap();
        assert!(state.settings().is_ok());
    }
}

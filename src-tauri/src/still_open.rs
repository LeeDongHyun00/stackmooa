//! 창을 닫아도 앱이 켜져 있다는 것을 한 번은 꼭 알게 한다(D-1).
//!
//! 운영체제 알림은 뜨지 않아도 떴다고 답할 수 있어(tauri-plugin-notification 2.8) 그것만 믿지 않는다.
//! 처음 닫은 뒤 창을 다시 열면 창 안에서도 말하고, 사용자가 확인을 눌러야 끝난다.

use crate::store::{Store, StoreError};

/// 창을 처음 닫았다고 적어 두는 설정의 이름
const TOLD: &str = "still_open_told";
/// 창 안의 안내를 사용자가 확인했다고 적어 두는 설정의 이름
const SEEN: &str = "still_open_seen";

/// 창을 닫았다고 적는다. 처음 닫은 것이면 참
pub fn first_close(store: &Store) -> Result<bool, StoreError> {
    if store.setting(TOLD)? == Some(true) {
        return Ok(false);
    }
    store.save_setting(TOLD, &true)?;
    Ok(true)
}

/// 창 안에서 아직 말해야 하면 참
pub fn is_waiting(store: &Store) -> Result<bool, StoreError> {
    Ok(store.setting(TOLD)? == Some(true) && store.setting(SEEN)? != Some(true))
}

pub fn seen(store: &Store) -> Result<(), StoreError> {
    store.save_setting(SEEN, &true)
}

#[cfg(test)]
mod tests {
    use super::{first_close, is_waiting, seen};
    use crate::store::Store;
    use crate::testing::TempDir;

    #[test]
    fn waits_from_the_first_close_until_the_user_has_seen_it() {
        let dir = TempDir::new();
        let path = dir.path().join("a.db");
        let store = Store::open(&path).unwrap();
        assert!(!is_waiting(&store).unwrap(), "닫은 적이 없으면 말하지 않는다");

        assert!(first_close(&store).unwrap());
        assert!(!first_close(&store).unwrap(), "운영체제 알림은 한 번만 보낸다");
        drop(store);
        let store = Store::open(&path).unwrap();
        assert!(is_waiting(&store).unwrap(), "앱을 다시 켜도 남는다");

        seen(&store).unwrap();
        assert!(!is_waiting(&store).unwrap());
        assert!(!first_close(&store).unwrap());
        assert!(!is_waiting(&store).unwrap(), "다시 닫아도 되풀이하지 않는다");
    }
}

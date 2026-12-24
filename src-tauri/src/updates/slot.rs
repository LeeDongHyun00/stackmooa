//! 받아 둔 업데이트 하나를 둔다. 새 판을 확인하고 내려받는 동안에도 잠기지 않아 언제든 설치할 수 있다.

use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};

/// 설치를 해 본 결과
#[derive(Debug, PartialEq, Eq)]
pub enum Tried<E> {
    Nothing,
    /// 다른 곳에서 설치하는 중이다. 기다리지 않는다. 설치하는 쪽이 주 스레드를 쓰기도 해서, 거기서 기다리면 둘 다 멈춘다.
    Busy,
    Installed,
    Failed(E),
}

impl<E> Tried<E> {
    /// 오류는 report에 넘기고 결과만 남긴다.
    pub fn report(self, report: impl FnOnce(E)) -> Tried<()> {
        match self {
            Self::Nothing => Tried::Nothing,
            Self::Busy => Tried::Busy,
            Self::Installed => Tried::Installed,
            Self::Failed(error) => {
                report(error);
                Tried::Failed(())
            }
        }
    }
}

pub struct Slot<T> {
    ready: Mutex<Option<T>>,
    /// 설치는 한 번에 하나만 한다.
    installing: Mutex<()>,
}

impl<T> Default for Slot<T> {
    fn default() -> Self {
        Self { ready: Mutex::new(None), installing: Mutex::new(()) }
    }
}

impl<T: Clone> Slot<T> {
    fn ready(&self) -> MutexGuard<'_, Option<T>> {
        self.ready.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn get(&self) -> Option<T> {
        self.ready().clone()
    }

    pub fn put(&self, ready: T) {
        *self.ready() = Some(ready);
    }

    pub fn clear(&self) {
        *self.ready() = None;
    }

    /// 받아 둔 것이 있으면 설치한다. 실패하면 그대로 남고, 되면 비운다.
    pub fn install<E>(&self, run: impl FnOnce(&T) -> Result<(), E>) -> Tried<E> {
        let _one_at_a_time = match self.installing.try_lock() {
            Ok(guard) => guard,
            Err(TryLockError::Poisoned(broken)) => broken.into_inner(),
            Err(TryLockError::WouldBlock) => return Tried::Busy,
        };
        let Some(ready) = self.get() else { return Tried::Nothing };
        match run(&ready) {
            Ok(()) => {
                self.clear();
                Tried::Installed
            }
            Err(error) => Tried::Failed(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Slot, Tried};

    #[test]
    fn a_failed_install_keeps_what_was_downloaded() {
        let slot = Slot::default();
        slot.put("0.0.2");
        assert_eq!(slot.install(|_| Err::<(), _>("거절")), Tried::Failed("거절"));
        assert_eq!(slot.get(), Some("0.0.2"));
        assert_eq!(slot.install(|_| Ok::<(), &str>(())), Tried::Installed);
        assert_eq!(slot.install(|_| Ok::<(), &str>(())), Tried::Nothing, "같은 것을 두 번 설치하지 않는다");
    }

    #[test]
    fn quitting_does_not_wait_for_an_install_in_progress() {
        let slot = Slot::default();
        slot.put("0.0.2");
        let during = slot.install(|_| {
            assert_eq!(slot.install(|_| Ok::<(), &str>(())), Tried::Busy);
            Ok::<(), &str>(())
        });
        assert_eq!(during, Tried::Installed);
    }
}

//! Whether the small window is there at all. The switch in the settings asks, so that it never says "on" for a window that could not start or has ended.

use std::sync::atomic::{AtomicBool, Ordering};

pub struct Life(AtomicBool);

/// As long as it is kept, the window counts as there. A thread that panics lets it go too.
pub struct Living<'a>(&'a Life);

impl Life {
    pub const fn new() -> Self {
        Self(AtomicBool::new(false))
    }

    pub fn is_on(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }

    /// None: it is there already.
    pub fn begin(&self) -> Option<Living<'_>> {
        // Made only if it is wanted: letting one go ends the life.
        (!self.0.swap(true, Ordering::AcqRel)).then(|| Living(self))
    }
}

impl Drop for Living<'_> {
    fn drop(&mut self) {
        self.0.0.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::Life;

    #[test]
    fn there_is_one_at_a_time_and_after_its_end_another_can_begin() {
        static LIFE: Life = Life::new();
        assert!(!LIFE.is_on());
        let living = LIFE.begin().unwrap();
        assert!(LIFE.is_on() && LIFE.begin().is_none() && LIFE.is_on());
        let ended = std::thread::spawn(move || {
            let _living = living;
            panic!("the window broke");
        });
        assert!(ended.join().is_err());
        assert!(!LIFE.is_on() && LIFE.begin().is_some());
    }
}

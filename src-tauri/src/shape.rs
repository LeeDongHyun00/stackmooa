//! Size and place of the window. The window of Tauri's mock runtime forgets what it is told, so the tests get one that remembers.

#[cfg(not(test))]
pub use tauri::Window as Shape;

#[cfg(not(test))]
pub fn of<R: tauri::Runtime>(window: &tauri::Window<R>) -> Shape<R> {
    window.clone()
}

#[cfg(test)]
pub use remembering::{Remembered, Screen, Shape, of};

#[cfg(test)]
mod remembering {
    use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalRect, PhysicalSize, Position, Result, Runtime, Size, Window};

    use crate::window::Visits;

    #[derive(Debug, Clone, Copy)]
    pub struct Screen(pub PhysicalRect<i32, u32>);

    impl Screen {
        pub fn work_area(&self) -> &PhysicalRect<i32, u32> {
            &self.0
        }

        #[expect(clippy::unused_self, reason = "the monitor of Tauri has this method")]
        pub fn scale_factor(&self) -> f64 {
            1.0
        }
    }

    #[derive(Debug, Default, Clone)]
    pub struct Remembered {
        pub position: PhysicalPosition<i32>,
        pub size: PhysicalSize<u32>,
        pub is_maximized: bool,
        pub is_minimized: bool,
        pub is_fullscreen: bool,
        pub screens: Vec<Screen>,
    }

    impl Remembered {
        /// What a person sees of it
        pub fn place(&self) -> (PhysicalPosition<i32>, PhysicalSize<u32>, bool) {
            (self.position, self.size, self.is_maximized)
        }
    }

    /// The methods of `tauri::Window` that the app uses for size and place
    pub struct Shape<R: Runtime>(AppHandle<R>);

    pub fn of<R: Runtime>(window: &Window<R>) -> Shape<R> {
        Shape(window.app_handle().clone())
    }

    impl<R: Runtime> Shape<R> {
        fn with<T>(&self, work: impl FnOnce(&mut Remembered) -> T) -> Result<T> {
            Ok(work(&mut self.0.state::<Visits>().shape.lock().unwrap()))
        }

        pub fn is_visible(&self) -> Result<bool> {
            self.with(|_| true)
        }

        pub fn is_minimized(&self) -> Result<bool> {
            self.with(|now| now.is_minimized)
        }

        pub fn is_maximized(&self) -> Result<bool> {
            self.with(|now| now.is_maximized)
        }

        pub fn is_fullscreen(&self) -> Result<bool> {
            self.with(|now| now.is_fullscreen)
        }

        pub fn outer_position(&self) -> Result<PhysicalPosition<i32>> {
            self.with(|now| now.position)
        }

        pub fn inner_size(&self) -> Result<PhysicalSize<u32>> {
            self.with(|now| now.size)
        }

        pub fn outer_size(&self) -> Result<PhysicalSize<u32>> {
            self.inner_size()
        }

        pub fn available_monitors(&self) -> Result<Vec<Screen>> {
            self.with(|now| now.screens.clone())
        }

        pub fn current_monitor(&self) -> Result<Option<Screen>> {
            self.with(|now| now.screens.first().copied())
        }

        pub fn set_position(&self, position: impl Into<Position>) -> Result<()> {
            let position = position.into().to_physical(1.0);
            self.with(|now| now.position = position)
        }

        pub fn set_size(&self, size: impl Into<Size>) -> Result<()> {
            let size = size.into().to_physical(1.0);
            self.with(|now| now.size = size)
        }

        pub fn center(&self) -> Result<()> {
            Ok(())
        }

        pub fn maximize(&self) -> Result<()> {
            self.with(|now| now.is_maximized = true)
        }

        pub fn unmaximize(&self) -> Result<()> {
            self.with(|now| now.is_maximized = false)
        }

        pub fn set_fullscreen(&self, is_fullscreen: bool) -> Result<()> {
            self.with(|now| now.is_fullscreen = is_fullscreen)
        }
    }
}

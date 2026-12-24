//! 창을 없앴다가 다시 만들 때 두었던 크기와 자리를 되살린다. 앱을 끄면 잊는다.

use tauri::{PhysicalPosition, PhysicalRect, PhysicalSize, Runtime, WebviewWindow, Window};

/// 창의 위쪽이 화면에 이만큼은 걸쳐 있어야 마우스로 잡을 수 있다.
const GRIP: i32 = 100;
/// 창 버튼이 있는 줄(32px)의 가운데
const BAR_MIDDLE: i32 = 16;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// 최대화하지 않았을 때의 자리와 크기
    position: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
    is_maximized: bool,
}

/// 창이 알린 일. 최대화할 때 Windows는 자리를 먼저, 크기와 최대화했다는 것을 나중에 알린다.
#[derive(Clone, Copy, PartialEq)]
pub enum Change {
    Moved,
    Resized,
}

impl Place {
    /// 보이지 않거나 최소화했거나 전체 화면이면 두었던 자리가 아니다.
    pub fn of<R: Runtime>(window: &Window<R>) -> Option<Self> {
        let is_elsewhere = !window.is_visible().ok()? || window.is_minimized().ok()? || window.is_fullscreen().ok()?;
        if is_elsewhere {
            return None;
        }
        Some(Self { position: window.outer_position().ok()?, size: window.inner_size().ok()?, is_maximized: window.is_maximized().ok()? })
    }

    /// 앞에 적은 것에 지금 본 것을 더한다. 최대화한 창에서는 최대화했다는 것만 더한다.
    pub fn after(last: Option<Self>, now: Self, change: Change) -> Self {
        match last {
            Some(last) if now.is_maximized => Self { is_maximized: true, ..last },
            // 크기도 바뀌었으면 최대화하는 도중일 수 있다. 곧 Resized가 온다.
            Some(last) if change == Change::Moved && now.size != last.size => last,
            _ => now,
        }
    }

    /// 모니터를 빼면 두었던 자리가 어느 화면에도 없을 수 있다.
    fn is_reachable(&self, screens: &[PhysicalRect<i32, u32>]) -> bool {
        let (left, right, bar) = (self.position.x, self.position.x + self.size.width.cast_signed(), self.position.y + BAR_MIDDLE);
        screens.iter().any(|screen| {
            let (from, top) = (screen.position.x, screen.position.y);
            let (to, bottom) = (from + screen.size.width.cast_signed(), top + screen.size.height.cast_signed());
            // 더 작은 화면으로 바뀌었으면 오른쪽 위의 창 버튼이 화면 밖으로 나간다.
            let is_too_wide = self.size.width > screen.size.width && right > to;
            right.min(to) - left.max(from) >= GRIP && (top..bottom).contains(&bar) && !is_too_wide
        })
    }

    /// 창을 두었던 대로 놓는다. 갈 수 없는 자리면 지금 있는 화면의 가운데에, 그 화면보다 크지 않게 놓는다.
    pub fn restore<R: Runtime>(self, window: &WebviewWindow<R>) -> tauri::Result<()> {
        let screens: Vec<_> = window.available_monitors()?.iter().map(|monitor| *monitor.work_area()).collect();
        if self.is_reachable(&screens) {
            // 배율이 다른 화면으로 옮기면 크기가 바뀐다. 자리를 먼저 정한다.
            window.set_position(self.position)?;
            window.set_size(self.size)?;
        } else if let Some(monitor) = window.current_monitor()? {
            let (inner, outer, area) = (window.inner_size()?, window.outer_size()?, monitor.work_area().size);
            let most = |area: u32, outer: u32, inner: u32| area.saturating_sub(outer.saturating_sub(inner));
            let size = (most(area.width, outer.width, inner.width), most(area.height, outer.height, inner.height));
            window.set_size(PhysicalSize::new(self.size.width.min(size.0), self.size.height.min(size.1)))?;
            window.center()?;
        }
        if self.is_maximized { window.maximize() } else { Ok(()) }
    }
}

#[cfg(test)]
mod tests {
    use super::{Change, Place};
    use tauri::{PhysicalPosition, PhysicalRect, PhysicalSize};

    fn place(x: i32, y: i32, width: u32, height: u32) -> Place {
        Place { position: PhysicalPosition::new(x, y), size: PhysicalSize::new(width, height), is_maximized: false }
    }

    fn screen(x: i32, y: i32) -> PhysicalRect<i32, u32> {
        PhysicalRect { position: PhysicalPosition::new(x, y), size: PhysicalSize::new(1920, 1032) }
    }

    #[test]
    fn remembers_where_the_window_was_before_it_was_maximized() {
        let normal = place(200, 100, 1000, 700);
        let growing = place(-8, -8, 1920, 1032);
        let maximized = Place { is_maximized: true, ..growing };
        let moved = Place::after(Some(normal), growing, Change::Moved);
        assert_eq!(moved, normal, "최대화했다는 것을 알기 전에 온 자리는 적지 않는다");
        let kept = Place::after(Some(moved), maximized, Change::Resized);
        assert_eq!(kept, Place { is_maximized: true, ..normal });
        assert_eq!(Place::after(Some(kept), maximized, Change::Moved), kept);
        assert_eq!(Place::after(Some(kept), normal, Change::Resized), normal, "되돌리면 최대화가 아니다");
    }

    #[test]
    fn follows_moves_and_new_sizes() {
        let first = place(200, 100, 1000, 700);
        assert_eq!(Place::after(None, first, Change::Resized), first);
        assert_eq!(Place::after(Some(first), place(300, 50, 1000, 700), Change::Moved), place(300, 50, 1000, 700));
        assert_eq!(Place::after(Some(first), place(200, 100, 1200, 700), Change::Resized), place(200, 100, 1200, 700));
    }

    #[test]
    fn goes_back_only_where_the_window_can_be_grabbed() {
        let both = [screen(0, 0), screen(1920, 0)];
        let on_second = place(2000, 100, 1000, 700);
        assert!(on_second.is_reachable(&both));
        assert!(!on_second.is_reachable(&both[..1]), "둘째 모니터를 뺐다");
        assert!(place(-880, 0, 1000, 700).is_reachable(&both), "왼쪽으로 많이 밀어 둔 창");
        assert!(!place(-950, 0, 1000, 700).is_reachable(&both), "50px만 걸친 창");
        assert!(!place(0, -200, 1000, 700).is_reachable(&both), "위쪽이 화면 밖이면 잡을 수 없다");
        assert!(!place(0, 1030, 1000, 700).is_reachable(&both), "작업 표시줄 뒤");
        assert!(!on_second.is_reachable(&[]));
        assert!(!place(50, 50, 2400, 900).is_reachable(&both[..1]), "큰 모니터를 빼 창 버튼이 화면 밖으로 나갔다");
        assert!(place(-600, 50, 2400, 900).is_reachable(&both[..1]), "화면보다 넓어도 창 버튼이 보인다");
        assert!(place(50, 50, 2400, 900).is_reachable(&both), "두 화면에 걸쳐 펼친 창");
    }
}

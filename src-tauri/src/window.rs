//! 창 하나를 만들고, 닫으면 숨기고, 오래 숨겨 두면 없앤다.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tauri::webview::NewWindowResponse;
use tauri::window::Color;
use tauri::{AppHandle, LogicalSize, Manager, PhysicalSize, Runtime, Url, Webview, WebviewUrl, WebviewWindowBuilder, Window, WindowEvent};
use tauri_plugin_notification::NotificationExt;

use crate::contracts::demo::RecordingSize;
use crate::contracts::ipc::{StillOpen, Theme};
use crate::home::Feed;
use crate::place::{Change, Place};
use crate::state::AppState;
use crate::texts::text;
use crate::{demo, dialog, events, still_open};

pub const LABEL: &str = "main";
pub const STILL_OPEN_TITLE: &str = "notice.still_open.title";
pub const STILL_OPEN_BODY: &str = "notice.still_open.body";

/// 이만큼 숨겨 두면 웹뷰를 없애 메모리를 돌려준다(01-architecture.md 12장).
const KEEP_HIDDEN: Duration = Duration::from_secs(10 * 60);
const DROP_AT_MOST: Duration = Duration::from_secs(5);
const LOOK_EVERY: Duration = Duration::from_millis(100);
/// 창이 녹화할 크기가 되는지 이만큼까지 본다.
const FIT_AT_MOST: u32 = 30;
const SIZE: (f64, f64) = (1280.0, 800.0);
const MIN_SIZE: (f64, f64) = (960.0, 640.0);
/// Windows의 창에는 보이지 않는 테두리가 왼쪽, 오른쪽, 아래에 8px, 위에 1px 있다. 그만큼 비워야 창 버튼이 잘리지 않는다.
const EDGE: (f64, f64) = (16.0, 9.0);
const PAGE: &str = "index.html";
/// 없앤 창을 다시 만들 때. 앱을 새로 켠 것이 아니므로 화면이 시작 화면을 건너뛴다(src/first-open.ts).
const PAGE_AGAIN: &str = "index.html#again";
/// tokens.json의 sheet. 웹뷰가 그리기 전의 바탕이다.
const SHEET_LIGHT: Color = Color(0xF4, 0xF8, 0xF7, 0xFF);
const SHEET_DARK: Color = Color(0x0F, 0x1E, 0x20, 0xFF);

/// 창을 보이거나 숨길 때마다 하나씩 는다. 오래된 "없애기" 예약을 알아본다.
#[derive(Default)]
pub struct Visits {
    count: AtomicU64,
    /// 잇달아 열어도 창이 둘 만들어지지 않게 한다.
    opening: Mutex<()>,
    /// 전체 화면을 푸는 중이면 참. 그동안 또 닫아도 바로 숨기지 않는다.
    leaving: AtomicBool,
    /// 준비가 끝나기 전에 창을 열어 달라고 했으면 참
    asked_early: AtomicBool,
    /// 켜진 뒤로 창을 한 번이라도 만들었으면 참
    was_created: AtomicBool,
    /// 저장 파일이 고장 나 적지 못한 채로, 닫아도 켜져 있다고 말했으면 참
    told_unsaved: AtomicBool,
    /// 창이 보이지 않아 웹뷰에 그리기를 멈추게 했으면 참
    is_resting: AtomicBool,
    /// 창을 두었던 크기와 자리. 없앤 창을 다시 만들 때 쓴다.
    place: Mutex<Option<Place>>,
    /// 녹화 장면이 창의 크기를 정해 두었으면 참. 그동안의 크기와 자리는 사용자가 둔 것이 아니다.
    is_recording: AtomicBool,
}

impl Visits {
    fn place(&self) -> MutexGuard<'_, Option<Place>> {
        self.place.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 켜진 뒤로 창을 한 번이라도 열었으면 참
    pub fn was_opened(&self) -> bool {
        self.count.load(Ordering::Relaxed) > 0
    }

    #[cfg(test)]
    pub fn open_for_test(&self) {
        self.count.fetch_add(1, Ordering::Relaxed);
    }
}

pub fn native_theme(theme: Theme) -> Option<tauri::Theme> {
    match theme {
        Theme::System => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    }
}

/// 앱의 화면만 연다. 링크나 끼어든 스크립트가 다른 주소로 데려가지 못한다.
fn is_own_page(url: &Url) -> bool {
    // 운영체제마다 앱이 쓰는 주소는 하나다. 다른 쪽 주소는 이 컴퓨터의 다른 프로그램이 답할 수 있다.
    let own = if cfg!(windows) { ("http", Some("tauri.localhost")) } else { ("tauri", Some("localhost")) };
    (url.scheme(), url.host_str()) == own && url.port().is_none() || is_dev_page(url)
}

fn is_dev_page(url: &Url) -> bool {
    tauri::is_dev() && url.scheme() == "http" && url.host_str() == Some("localhost") && url.port() == Some(1420)
}

/// 창을 앞으로 가져온다. 없으면 만든다. 이벤트 안에서 창을 만들면 Windows에서 멈출 수 있어 따로 돌린다.
pub fn show<R: Runtime>(app: &AppHandle<R>) {
    let visits = app.state::<Visits>();
    // 두 번째로 켠 앱의 신호는 준비가 끝나기 전에도 온다. 먼저 적고 나서 봐야 show_if_asked와 엇갈려도 놓치지 않는다.
    visits.asked_early.store(true, Ordering::SeqCst);
    if app.try_state::<AppState>().is_none() {
        return;
    }
    visits.asked_early.store(false, Ordering::SeqCst);
    visits.count.fetch_add(1, Ordering::Relaxed);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(error) = open(&app) {
            log::error!("창을 열지 못했다: {error}");
            dialog::show_from_anywhere(&app, app.state::<AppState>().settings_or_default().locale, dialog::NO_WINDOW);
        }
    });
}

/// 준비가 끝난 뒤에 부른다.
pub fn show_if_asked<R: Runtime>(app: &AppHandle<R>) {
    if app.state::<Visits>().asked_early.load(Ordering::SeqCst) {
        show(app);
    }
}

fn open<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let visits = app.state::<Visits>();
    let _one_at_a_time = visits.opening.lock().unwrap_or_else(PoisonError::into_inner);
    let window = match app.get_webview_window(LABEL) {
        Some(window) => {
            remind_still_open(app);
            window
        }
        None => create(app)?,
    };
    // 창보다 먼저 깨워야 빈 창이 보이지 않는다.
    set_resting(app, false);
    window.show()?;
    // 그 사이에 닫기가 끼어들어 다시 재웠을 수 있다.
    set_resting(app, false);
    window.unminimize()?;
    remember_place(&window.as_ref().window(), Change::Resized);
    window.set_focus()
}

fn create<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<tauri::WebviewWindow<R>> {
    let theme = native_theme(app.state::<AppState>().settings_or_default().theme);
    let was_created = &app.state::<Visits>().was_created;
    let page = if was_created.load(Ordering::Relaxed) { PAGE_AGAIN } else { PAGE };
    let least = least_size(app);
    // 창을 만드는 동안 온 이벤트가 덮어쓰기 전에 읽는다.
    let place = *app.state::<Visits>().place();
    let builder = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App(page.into()))
        .title("StackMooa")
        // Windows의 제목 표시줄은 없애고 창 버튼을 화면이 그린다(src/components/WindowControls.tsx). 가장자리를 끌어 크기를 바꾸는 것은 Tauri가 맡는다.
        .decorations(!cfg!(windows))
        .inner_size(SIZE.0, SIZE.1)
        .min_inner_size(least.0, least.1)
        // 작업 영역보다 크면 줄인다. 넘친 채로 가운데에 두면 창 버튼이 화면 밖으로 나갈 수 있다.
        .prevent_overflow_with_margin(LogicalSize::new(EDGE.0, EDGE.1))
        .center()
        .theme(theme)
        .visible(false)
        // F5와 Ctrl+P 같은 브라우저의 단축키를 끈다. 붙여넣기와 전체 선택은 그대로다.
        .browser_accelerator_keys(tauri::is_dev())
        .on_navigation(is_own_page)
        .on_new_window(|_, _| NewWindowResponse::Deny);
    let window = builder.build()?;
    color_behind(app, window.theme()?);
    if let Some(Err(error)) = place.map(|place| place.restore(&window)) {
        log::warn!("창을 두었던 자리로 되돌리지 못했다: {error}");
    }
    was_created.store(true, Ordering::Relaxed);
    app.state::<Visits>().is_resting.store(false, Ordering::Relaxed);
    Ok(window)
}

/// 웹뷰가 그리기 전에 잠깐 보이는 바탕을 화면과 같은 색으로 둔다. 그러지 않으면 어두운 화면을 다시 열 때 하얗게 번쩍인다.
pub fn color_behind<R: Runtime>(app: &AppHandle<R>, theme: tauri::Theme) {
    let color = if theme == tauri::Theme::Dark { SHEET_DARK } else { SHEET_LIGHT };
    let window = app.get_webview_window(LABEL);
    // WebviewWindow의 것은 창과 웹뷰의 바탕을 함께 바꾼다.
    if let Some(Err(error)) = window.map(|window| window.set_background_color(Some(color))) {
        log::warn!("창의 바탕색을 바꾸지 못했다: {error}");
    }
}

/// 작업 영역이 최소 크기보다도 작으면 최소 크기를 거기에 맞춘다.
fn least_size<R: Runtime>(app: &AppHandle<R>) -> (f64, f64) {
    let Ok(Some(monitor)) = app.primary_monitor() else { return MIN_SIZE };
    let room = monitor.work_area().size.to_logical::<f64>(monitor.scale_factor());
    fit_least((room.width, room.height))
}

fn fit_least(room: (f64, f64)) -> (f64, f64) {
    (MIN_SIZE.0.min(room.0 - EDGE.0), MIN_SIZE.1.min(room.1 - EDGE.1))
}

pub fn on_event<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    match event {
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            close(window);
        }
        WindowEvent::Resized(_) => {
            rest_while_minimized(window);
            remember_place(window, Change::Resized);
        }
        WindowEvent::Moved(_) => remember_place(window, Change::Moved),
        WindowEvent::Destroyed => forget_screens(window.app_handle()),
        WindowEvent::ThemeChanged(theme) => color_behind(window.app_handle(), *theme),
        _ => {}
    }
}

/// 없어진 창으로는 화면을 보내지 않는다. 보내도 실패했다고 알려 주지 않는다. 다시 열면 첫 화면이므로 데모도 끝난다.
fn forget_screens<R: Runtime>(app: &AppHandle<R>) {
    app.state::<Feed>().unsubscribe();
    demo::stop(app);
}

fn remember_place<R: Runtime>(window: &Window<R>, change: Change) {
    if window.state::<Visits>().is_recording.load(Ordering::SeqCst) {
        return;
    }
    // 잠근 채로 창에 묻지 않는다. 묻는 동안 창의 이벤트가 이 함수를 또 부를 수 있다.
    let Some(now) = Place::of(window) else { return };
    let visits = window.state::<Visits>();
    let mut place = visits.place();
    *place = Some(Place::after(*place, now, change));
}

fn close<R: Runtime>(window: &Window<R>) {
    if window.state::<Visits>().leaving.load(Ordering::Relaxed) {
        return;
    }
    // macOS의 전체 화면에서 바로 숨기면 검은 화면이 남는다(tauri #10580).
    if cfg!(target_os = "macos") && window.is_fullscreen().unwrap_or(false) {
        leave_fullscreen_then_hide(window);
    } else {
        hide(window);
    }
}

fn hide<R: Runtime>(window: &Window<R>) {
    if let Err(error) = window.hide() {
        log::warn!("창을 숨기지 못했다: {error}");
        return;
    }
    let app = window.app_handle();
    demo::pause(app);
    set_resting(app, true);
    tell_still_open(app);
    drop_later(app);
}

/// 최소화하고 되돌릴 때 크기 이벤트가 온다. 숨긴 창을 깨우는 것은 open이 한다.
fn rest_while_minimized<R: Runtime>(window: &Window<R>) {
    let is_minimized = window.is_minimized().unwrap_or(false);
    if is_minimized {
        demo::pause(window.app_handle());
    }
    if is_minimized || window.is_visible().unwrap_or(true) {
        set_resting(window.app_handle(), is_minimized);
    }
}

/// Windows의 웹뷰는 창을 숨기거나 최소화해도 모르고 계속 그린다. 보이지 않는다고 알려야 멈춘다. macOS의 웹뷰는 스스로 안다.
fn set_resting<R: Runtime>(app: &AppHandle<R>, is_resting: bool) {
    let told = &app.state::<Visits>().is_resting;
    if !cfg!(windows) || told.load(Ordering::Relaxed) == is_resting {
        return;
    }
    let Some(window) = app.get_webview_window(LABEL) else { return };
    told.store(is_resting, Ordering::Relaxed);
    let webview: &Webview<R> = window.as_ref();
    let done = if is_resting { webview.hide() } else { webview.show().and_then(|()| refocus(&window)) };
    if let Err(error) = done {
        log::warn!("웹뷰를 멈추거나 깨우지 못했다: {error}");
    }
}

/// 숨은 웹뷰는 초점을 받지 못한다. 창이 먼저 초점을 받았으면 넘겨준다.
fn refocus<R: Runtime>(window: &tauri::WebviewWindow<R>) -> tauri::Result<()> {
    if window.is_focused()? { AsRef::<Webview<R>>::as_ref(window).set_focus() } else { Ok(()) }
}

/// is_fullscreen은 풀기 시작하자마자 거짓이 되어 믿을 수 없다. 창의 크기가 바뀌고 멈출 때까지 기다린다.
fn leave_fullscreen_then_hide<R: Runtime>(window: &Window<R>) {
    let full = window.inner_size().unwrap_or_default();
    if let Err(error) = window.set_fullscreen(false) {
        log::warn!("전체 화면을 풀지 못했다: {error}");
        return;
    }
    let visits = window.state::<Visits>();
    visits.leaving.store(true, Ordering::Relaxed);
    let visit = visits.count.load(Ordering::Relaxed);
    let window = window.clone();
    tauri::async_runtime::spawn(async move {
        let mut sizes = Vec::new();
        while !has_left_fullscreen(full, &sizes) {
            tokio::time::sleep(LOOK_EVERY).await;
            sizes.push(window.inner_size().unwrap_or(full));
        }
        let visits = window.state::<Visits>();
        visits.leaving.store(false, Ordering::Relaxed);
        // 그사이 다시 열었으면 숨기지 않는다.
        if visits.count.load(Ordering::Relaxed) == visit {
            hide(&window);
        }
    });
}

/// 풀리는 움직임은 1초가 안 걸린다. 크기가 바뀌지 않아도 언젠가는 숨긴다.
fn has_left_fullscreen(full: PhysicalSize<u32>, sizes: &[PhysicalSize<u32>]) -> bool {
    let (at_least, still, at_most) = (10, 5, 50);
    let is_still = sizes.len() >= still && sizes[sizes.len() - still..].iter().all(|size| *size != full && Some(size) == sizes.last());
    sizes.len() >= at_most || sizes.len() >= at_least && is_still
}

/// 처음 닫을 때 한 번만 알린다. 창에도 알려 두어 다시 열었을 때 창 안에서 한 번 더 말한다.
fn tell_still_open<R: Runtime>(app: &AppHandle<R>) {
    let state = app.state::<AppState>();
    let is_first = state.store().and_then(|store| still_open::first_close(&store)).unwrap_or_else(|error| {
        log::warn!("창을 처음 닫았는지 적지 못했다: {error}");
        // 저장 파일이 고장 나도 알리기는 한다. 닫을 때마다 되풀이하지는 않는다.
        !app.state::<Visits>().told_unsaved.swap(true, Ordering::Relaxed)
    });
    if !is_first {
        return;
    }
    events::send(app, &StillOpen {});
    let settings = state.settings_or_default();
    if !settings.os_notifications {
        return;
    }
    let (title, body) = (text(settings.locale, STILL_OPEN_TITLE), text(settings.locale, STILL_OPEN_BODY));
    if let Err(error) = app.notification().builder().title(title).body(body).show() {
        log::warn!("창을 닫아도 켜져 있다고 운영체제 알림으로 알리지 못했다: {error}");
    }
}

/// 켜지자마자 닫으면 화면이 듣기 전이라 처음 보낸 알림을 놓친다. 다시 열 때 아직 확인하지 않았으면 또 보낸다.
/// 새로 만드는 창은 app_start의 답으로 안다.
fn remind_still_open<R: Runtime>(app: &AppHandle<R>) {
    let is_waiting = app.state::<AppState>().store().and_then(|store| still_open::is_waiting(&store)).unwrap_or_else(|error| {
        log::warn!("닫아도 켜져 있다고 말했는지 읽지 못했다: {error}");
        false
    });
    if is_waiting {
        events::send(app, &StillOpen {});
    }
}

fn drop_later<R: Runtime>(app: &AppHandle<R>) {
    let visit = app.state::<Visits>().count.fetch_add(1, Ordering::Relaxed) + 1;
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(KEEP_HIDDEN).await;
        tauri::async_runtime::spawn_blocking(move || drop_hidden(&app, visit));
    });
}

/// 없애기는 부른 뒤에 일어난다. 그사이 트레이에서 열면 사라질 창을 보이게 되므로, 다 없어질 때까지 열기를 기다리게 한다.
fn drop_hidden<R: Runtime>(app: &AppHandle<R>, visit: u64) {
    let visits = app.state::<Visits>();
    let _one_at_a_time = visits.opening.lock().unwrap_or_else(PoisonError::into_inner);
    if visits.count.load(Ordering::Relaxed) != visit {
        return;
    }
    let Some(window) = app.get_webview_window(LABEL) else { return };
    if let Err(error) = window.destroy() {
        log::warn!("숨긴 창을 없애지 못했다: {error}");
        return;
    }
    let until = Instant::now() + DROP_AT_MOST;
    while app.get_webview_window(LABEL).is_some() && Instant::now() < until {
        std::thread::sleep(LOOK_EVERY);
    }
    // 다음 창은 녹화할 크기로 열리지 않는다. 열기는 이 함수가 끝날 때까지 기다린다.
    end_recording(app);
}

/// 창을 녹화할 크기로 맞춘다. 최대화나 전체 화면은 푼다. macOS에서는 푸는 데 시간이 걸려, 크기가 맞을 때까지 되풀이한다.
pub fn start_recording<R: Runtime>(app: &AppHandle<R>, size: &RecordingSize) {
    app.state::<Visits>().is_recording.store(true, Ordering::SeqCst);
    let (app, size) = (app.clone(), LogicalSize::new(size.width, size.height));
    tauri::async_runtime::spawn(async move {
        for _ in 0..FIT_AT_MOST {
            // 끝났는지 보는 것과 크기를 바꾸는 것 사이에 끝내기가 끼어들면, 녹화할 크기가 사용자의 자리로 남는다. 둘 다 메인 스레드에서 한 번에 한다.
            let fitted = on_main(&app, move |app| {
                let is_recording = app.state::<Visits>().is_recording.load(Ordering::SeqCst);
                app.get_webview_window(LABEL).filter(|_| is_recording).map(|window| fit(&window, size))
            });
            match fitted.await.flatten() {
                Some(Ok(false)) => tokio::time::sleep(LOOK_EVERY).await,
                Some(Err(error)) => return log::warn!("창을 녹화할 크기로 바꾸지 못했다: {error}"),
                Some(Ok(true)) | None => return,
            }
        }
        log::warn!("창이 녹화할 크기가 되지 않았다. 화면이 더 작을 수 있다");
    });
}

/// 이미 맞으면 참
fn fit<R: Runtime>(window: &tauri::WebviewWindow<R>, size: LogicalSize<u32>) -> tauri::Result<bool> {
    if window.is_fullscreen()? {
        window.set_fullscreen(false)?;
    } else if window.is_maximized()? {
        window.unmaximize()?;
    } else if window.inner_size()? == size.to_physical::<u32>(window.scale_factor()?) {
        return Ok(true);
    } else {
        window.set_size(size)?;
        window.center()?;
    }
    Ok(false)
}

/// 녹화하기 전의 크기와 자리로 되돌린다. 녹화 중이 아니었으면 아무것도 하지 않는다.
pub fn end_recording<R: Runtime>(app: &AppHandle<R>) {
    let handle = app.clone();
    let restore = move || {
        let visits = handle.state::<Visits>();
        if !visits.is_recording.load(Ordering::SeqCst) {
            return;
        }
        let place = *visits.place();
        if let (Some(place), Some(window)) = (place, handle.get_webview_window(LABEL))
            && let Err(error) = place.restore(&window)
        {
            log::warn!("녹화하기 전의 창으로 되돌리지 못했다: {error}");
        }
        visits.is_recording.store(false, Ordering::SeqCst);
    };
    if let Err(error) = app.run_on_main_thread(restore) {
        log::warn!("녹화를 끝내지 못했다: {error}");
    }
}

/// 메인 스레드에서 하고 그 답을 기다린다. 앱이 끝나는 중이면 답이 없다.
pub async fn on_main<R: Runtime, T: Send + 'static>(app: &AppHandle<R>, work: impl FnOnce(&AppHandle<R>) -> T + Send + 'static) -> Option<T> {
    let (sender, mut receiver) = tauri::async_runtime::channel(1);
    let handle = app.clone();
    let task = move || drop(sender.try_send(work(&handle)));
    app.run_on_main_thread(task).ok()?;
    receiver.recv().await
}

#[cfg(test)]
mod tests {
    use tauri::PhysicalSize;

    use super::{fit_least, has_left_fullscreen, is_own_page};

    #[test]
    fn the_least_size_never_exceeds_the_screen() {
        assert_eq!(fit_least((1920.0, 1032.0)), (960.0, 640.0));
        assert_eq!(fit_least((1366.0, 600.0)), (960.0, 591.0));
        assert_eq!(fit_least((911.0, 480.0)), (895.0, 471.0));
    }

    #[test]
    fn hides_only_after_the_window_has_shrunk_and_stopped() {
        let full = PhysicalSize::new(2000, 1000);
        let shrinking: Vec<_> = (0..12).map(|step| PhysicalSize::new(2000 - step * 10, 1000)).collect();
        let done = PhysicalSize::new(1280, 800);
        assert!(!has_left_fullscreen(full, &[]));
        assert!(!has_left_fullscreen(full, &[full; 20]));
        assert!(!has_left_fullscreen(full, &[done; 5]), "움직임이 끝날 시간을 준다");
        assert!(!has_left_fullscreen(full, &shrinking));
        assert!(has_left_fullscreen(full, &[shrinking, vec![done; 5]].concat()));
        assert!(has_left_fullscreen(full, &[full; 50]), "끝내 바뀌지 않아도 숨긴다");
    }

    #[test]
    fn stays_on_its_own_pages() {
        let (own, foreign) = if cfg!(windows) { ("http://tauri.localhost", "tauri://localhost") } else { ("tauri://localhost", "http://tauri.localhost") };
        for page in ["/", "/index.html", "/index.html#again"] {
            assert!(is_own_page(&format!("{own}{page}").parse().unwrap()), "{page}");
            assert!(!is_own_page(&format!("{foreign}{page}").parse().unwrap()), "{page}");
        }
        for other in [
            "https://example.com/",
            "https://tauri.localhost/",
            "http://tauri.localhost.example.com/",
            "http://tauri.localhost:8080/",
            "http://localhost:3000/",
            "file:///C:/a.html",
        ] {
            assert!(!is_own_page(&other.parse().unwrap()), "{other}");
        }
    }
}

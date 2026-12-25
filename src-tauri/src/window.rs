//! 창 하나를 만들고, 닫으면 숨기고, 오래 숨겨 두면 없앤다.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tauri::webview::NewWindowResponse;
use tauri::window::Color;
use tauri::{
    AppHandle, LogicalSize, Manager, PhysicalPosition, PhysicalRect, PhysicalSize, Runtime, Url, Webview, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    Window, WindowEvent,
};
use tauri_plugin_notification::NotificationExt;

use crate::contracts::demo::RecordingSize;
use crate::contracts::ipc::{StillOpen, Theme};
use crate::home::Feed;
use crate::place::{Change, Place};
use crate::shape::{self, Shape};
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
/// 창이 녹화할 크기가 되는지 이만큼까지 본다. macOS에서 전체 화면을 푸는 데 1초쯤 걸린다.
const FIT_AT_MOST: u32 = 60;
/// 전체 화면을 풀라고 한 뒤 이만큼은 아직 풀리는 중으로 본다.
const LEAVES_WITHIN: Duration = Duration::from_secs(2);
const SIZE: (f64, f64) = (1280.0, 800.0);
const MIN_SIZE: (f64, f64) = (960.0, 640.0);
/// Windows의 창에는 보이지 않는 테두리가 왼쪽, 오른쪽, 아래에 8px, 위에 1px 있다. 그만큼 비워야 창 버튼이 잘리지 않는다.
const EDGE: (f64, f64) = (16.0, 9.0);
/// 화면의 크기에 더해지는 창의 테두리. macOS에는 제목 표시줄이 있다.
const FRAME: (f64, f64) = if cfg!(windows) { EDGE } else { (0.0, 28.0) };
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
    /// 녹화를 시작할 때마다 는다. 앞의 녹화가 하던 일을 멈추게 한다.
    recordings: AtomicU64,
    /// 녹화하기 전에 전체 화면이었으면 참
    was_fullscreen: AtomicBool,
    /// 녹화하려고 전체 화면을 풀라고 한 때(macOS)
    left_fullscreen: Mutex<Option<Instant>>,
    #[cfg(test)]
    pub shape: Mutex<shape::Remembered>,
}

impl Visits {
    fn left_fullscreen(&self) -> MutexGuard<'_, Option<Instant>> {
        self.left_fullscreen.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_leaving_fullscreen(&self) -> bool {
        self.left_fullscreen().is_some_and(|since| since.elapsed() < LEAVES_WITHIN)
    }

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

fn create<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<WebviewWindow<R>> {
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
    if let Some(Err(error)) = place.map(|place| place.restore(&shape::of(&window.as_ref().window()))) {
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
    let Some(now) = Place::of(&shape::of(window)) else { return };
    let visits = window.state::<Visits>();
    let mut place = visits.place();
    *place = Some(Place::after(*place, now, change));
}

fn close<R: Runtime>(window: &Window<R>) {
    if window.state::<Visits>().leaving.load(Ordering::Relaxed) {
        return;
    }
    // macOS의 전체 화면에서 바로 숨기면 검은 화면이 남는다(tauri #10580).
    if cfg!(target_os = "macos") && (window.is_fullscreen().unwrap_or(false) || window.state::<Visits>().is_leaving_fullscreen()) {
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
    rest(window.app_handle(), shape::of(window).is_minimized().unwrap_or(false), window.is_visible().unwrap_or(true));
}

fn rest<R: Runtime>(app: &AppHandle<R>, is_minimized: bool, is_visible: bool) {
    if is_minimized {
        demo::pause(app);
    }
    if is_minimized || is_visible {
        set_resting(app, is_minimized);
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
fn refocus<R: Runtime>(window: &WebviewWindow<R>) -> tauri::Result<()> {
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

/// 창을 녹화할 크기로 바꾼다. 바랄 크기가 없으면 녹화를 끝낸다. 화면에 들어가지 않으면 창을 그대로 두고 그 크기를 돌려준다.
pub fn record<R: Runtime>(app: &AppHandle<R>, size: Option<RecordingSize>) -> Option<RecordingSize> {
    let Some(size) = size else {
        end_recording(app);
        return None;
    };
    let window = app.get_webview_window(LABEL)?;
    let monitor = shape::of(&window.as_ref().window()).current_monitor().ok().flatten().filter(|monitor| {
        let room = monitor.work_area().size.to_logical::<f64>(monitor.scale_factor());
        has_room(&size, (room.width, room.height))
    });
    let Some(monitor) = monitor else {
        log::info!("화면이 작아 창을 녹화할 크기로 바꾸지 않았다");
        return Some(size);
    };
    start_recording(&window, LogicalSize::new(size.width, size.height).to_physical(monitor.scale_factor()), *monitor.work_area());
    None
}

/// 작업 영역에 창 전체가 들어가면 참. 넘치면 창 버튼이나 재생 막대가 화면 밖으로 나간다.
fn has_room(size: &RecordingSize, room: (f64, f64)) -> bool {
    f64::from(size.width) + FRAME.0 <= room.0 && f64::from(size.height) + FRAME.1 <= room.1
}

/// `area`는 창이 들어가는지 본 화면이다. 크기를 바꾸면 창의 대부분이 옆 화면에 걸칠 수 있어, 그때 다시 묻지 않는다.
fn start_recording<R: Runtime>(window: &WebviewWindow<R>, size: PhysicalSize<u32>, area: PhysicalRect<i32, u32>) {
    let visits = window.state::<Visits>();
    let is_leaving_fullscreen = visits.is_leaving_fullscreen();
    if !visits.is_recording.swap(true, Ordering::SeqCst) {
        visits.was_fullscreen.store(is_leaving_fullscreen || shape::of(&window.as_ref().window()).is_fullscreen().unwrap_or(false), Ordering::SeqCst);
    }
    let number = visits.recordings.fetch_add(1, Ordering::SeqCst) + 1;
    let app = window.app_handle().clone();
    tauri::async_runtime::spawn(async move {
        let mut fitting = Fitting { is_leaving_fullscreen, ..Fitting::default() };
        for _ in 0..FIT_AT_MOST {
            // 끝났는지 보는 것과 크기를 바꾸는 것 사이에 끝내기가 끼어들면, 녹화할 크기가 사용자의 자리로 남는다. 둘 다 메인 스레드에서 한 번에 한다.
            let fitted = on_main(&app, move |app| {
                let visits = app.state::<Visits>();
                let is_mine = visits.is_recording.load(Ordering::SeqCst) && visits.recordings.load(Ordering::SeqCst) == number;
                app.get_webview_window(LABEL).filter(|_| is_mine).map(|window| fitting.go_on(&shape::of(&window.as_ref().window()), &visits, size, area))
            });
            match fitted.await.flatten() {
                Some(Ok(Some(more))) => fitting = more,
                Some(Err(error)) => return log::warn!("창을 녹화할 크기로 바꾸지 못했다: {error}"),
                Some(Ok(None)) | None => return,
            }
            tokio::time::sleep(LOOK_EVERY).await;
        }
        log::warn!("창이 녹화할 크기가 되지 않았다");
    });
}

/// 창을 녹화할 크기로 바꾸면서 이미 한 일. 하나를 한 번씩만 한다. 되풀이하면 그사이 창을 옮기는 사람의 손에서 창을 빼앗는다.
#[derive(Default)]
struct Fitting {
    /// 앞의 녹화가 풀라고 한 전체 화면이 아직 풀리는 중이면 참. 창은 벌써 전체 화면이 아니라고 답한다.
    is_leaving_fullscreen: bool,
    /// 전체 화면이던 크기와, 풀기 시작한 뒤에 본 크기들
    leaving: Option<(PhysicalSize<u32>, Vec<PhysicalSize<u32>>)>,
    was_unmaximized: bool,
    was_sized: bool,
}

/// 지금 본 창
struct Seen {
    is_fullscreen: bool,
    is_maximized: bool,
    size: PhysicalSize<u32>,
}

#[derive(Debug, PartialEq)]
enum Step {
    LeaveFullscreen,
    Unmaximize,
    Resize,
    Wait,
    Finished,
}

impl Fitting {
    /// 다음 일을 한다. 더 할 것이 없으면 `None`
    fn go_on<R: Runtime>(mut self, window: &Shape<R>, visits: &Visits, wanted: PhysicalSize<u32>, area: PhysicalRect<i32, u32>) -> tauri::Result<Option<Self>> {
        let seen = Seen { is_fullscreen: window.is_fullscreen()?, is_maximized: window.is_maximized()?, size: window.inner_size()? };
        match self.next(&seen) {
            Step::LeaveFullscreen => {
                *visits.left_fullscreen() = Some(Instant::now());
                window.set_fullscreen(false)?;
            }
            Step::Unmaximize => window.unmaximize()?,
            Step::Resize => {
                // 배율이 다른 화면으로 옮기면 크기가 바뀐다. 자리를 먼저 정한다.
                window.set_position(centred(area, wanted, window.outer_size()?, seen.size))?;
                window.set_size(wanted)?;
            }
            Step::Wait => {}
            Step::Finished => {
                if seen.size != wanted {
                    log::warn!("창이 녹화할 크기가 되지 않았다");
                }
                return Ok(None);
            }
        }
        Ok(Some(self))
    }

    fn next(&mut self, seen: &Seen) -> Step {
        if let Some((full, sizes)) = &mut self.leaving {
            sizes.push(seen.size);
            if seen.is_fullscreen || !self.was_sized && !has_left_fullscreen(*full, sizes) {
                return Step::Wait;
            }
        } else if seen.is_fullscreen || self.is_leaving_fullscreen {
            // 풀리는 중이면 처음 크기를 모른다. 다시 풀라고 하면, 그사이 되돌리기가 줄 세워 둔 전체 화면도 취소된다.
            let full = if seen.is_fullscreen { seen.size } else { PhysicalSize::default() };
            self.leaving = Some((full, Vec::new()));
            return Step::LeaveFullscreen;
        }
        if seen.is_maximized {
            return if std::mem::replace(&mut self.was_unmaximized, true) { Step::Wait } else { Step::Unmaximize };
        }
        // 이미 그 크기여도 한 번은 가운데로 옮긴다. 구석에 있으면 재생 막대가 화면 밖에 남는다.
        if std::mem::replace(&mut self.was_sized, true) { Step::Finished } else { Step::Resize }
    }
}

/// 테두리까지 더한 창이 화면의 가운데에 오는 자리
fn centred(area: PhysicalRect<i32, u32>, wanted: PhysicalSize<u32>, outer: PhysicalSize<u32>, inner: PhysicalSize<u32>) -> PhysicalPosition<i32> {
    let middle = |from: i32, room: u32, wanted: u32, frame: u32| from + (room.cast_signed() - (wanted + frame).cast_signed()) / 2;
    PhysicalPosition::new(
        middle(area.position.x, area.size.width, wanted.width, outer.width.saturating_sub(inner.width)),
        middle(area.position.y, area.size.height, wanted.height, outer.height.saturating_sub(inner.height)),
    )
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
        let was_fullscreen = visits.was_fullscreen.load(Ordering::SeqCst);
        if let Some(window) = handle.get_webview_window(LABEL)
            && let Err(error) = go_back(&shape::of(&window.as_ref().window()), place, was_fullscreen)
        {
            log::warn!("녹화하기 전의 창으로 되돌리지 못했다: {error}");
        }
        visits.is_recording.store(false, Ordering::SeqCst);
    };
    if let Err(error) = app.run_on_main_thread(restore) {
        log::warn!("녹화를 끝내지 못했다: {error}");
    }
}

/// 녹화하는 동안 사용자가 전체 화면으로 바꾸었으면 그대로 둔다.
fn go_back<R: Runtime>(window: &Shape<R>, place: Option<Place>, was_fullscreen: bool) -> tauri::Result<()> {
    if window.is_fullscreen()? {
        return Ok(());
    }
    if let Some(place) = place {
        place.restore(window)?;
    }
    if was_fullscreen { window.set_fullscreen(true) } else { Ok(()) }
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
    use tauri::test::{MockRuntime, mock_app};

    use super::*;
    use crate::contracts::ipc::DemoAction;
    use crate::testing::TempDir;

    #[test]
    fn the_least_size_never_exceeds_the_screen() {
        assert_eq!(fit_least((1920.0, 1032.0)), (960.0, 640.0));
        assert_eq!(fit_least((1366.0, 600.0)), (960.0, 591.0));
        assert_eq!(fit_least((911.0, 480.0)), (895.0, 471.0));
    }

    #[test]
    fn records_only_where_the_whole_window_fits() {
        let size = RecordingSize { width: 1280, height: 800 };
        let least = (1280.0 + FRAME.0, 800.0 + FRAME.1);
        assert!(has_room(&size, least));
        assert!(!has_room(&size, (least.0 - 1.0, least.1)) && !has_room(&size, (least.0, least.1 - 1.0)));
        assert!(has_room(&size, (1920.0, 1032.0)));
        assert!(!has_room(&size, (1280.0, 672.0)), "1920×1080 at 150 %");
        assert!(!has_room(&size, (1366.0, 720.0)), "1366×768");
    }

    const WANTED: PhysicalSize<u32> = PhysicalSize::new(1280, 800);

    fn seen(width: u32, is_fullscreen: bool, is_maximized: bool) -> Seen {
        Seen { is_fullscreen, is_maximized, size: PhysicalSize::new(width, 800) }
    }

    /// Doing a thing again would pull the window back from a person who moves or resizes it.
    #[test]
    fn a_recording_does_each_thing_to_the_window_only_once() {
        let mut fitting = Fitting::default();
        assert_eq!(fitting.next(&seen(1280, false, false)), Step::Resize, "it has the size, but not yet the middle");
        assert_eq!(fitting.next(&seen(1280, false, false)), Step::Finished);

        let mut fitting = Fitting::default();
        assert_eq!(fitting.next(&seen(1000, false, false)), Step::Resize);
        assert_eq!(fitting.next(&seen(1100, false, false)), Step::Finished, "a person made it another size");

        let mut fitting = Fitting::default();
        assert_eq!(fitting.next(&seen(1920, false, true)), Step::Unmaximize);
        assert_eq!(fitting.next(&seen(1920, false, true)), Step::Wait);
        assert_eq!(fitting.next(&seen(1000, false, false)), Step::Resize);
        assert_eq!(fitting.next(&seen(1280, false, false)), Step::Finished);
    }

    #[test]
    fn a_recording_waits_until_the_window_has_left_fullscreen() {
        let mut fitting = Fitting::default();
        assert_eq!(fitting.next(&seen(2000, true, false)), Step::LeaveFullscreen);
        assert_eq!(fitting.next(&seen(2000, true, false)), Step::Wait);
        let steps: Vec<_> = (0..12).map(|_| fitting.next(&seen(1000, false, false))).collect();
        let resized = steps.iter().position(|step| *step == Step::Resize).unwrap();
        assert!(steps[..resized].iter().all(|step| *step == Step::Wait) && resized >= 5, "{steps:?}");
        assert_eq!(steps[resized + 1], Step::Finished);
    }

    /// tao says that the window is not fullscreen as soon as it was told to leave.
    #[test]
    fn a_second_recording_waits_for_the_fullscreen_that_the_first_one_is_still_leaving() {
        let mut fitting = Fitting { is_leaving_fullscreen: true, ..Fitting::default() };
        assert_eq!(fitting.next(&seen(1700, false, false)), Step::LeaveFullscreen, "this also cancels a fullscreen that waits in line");
        for width in [1600, 1500, 1400, 1300, 1200, 1100, 1000, 1000] {
            assert_eq!(fitting.next(&seen(width, false, false)), Step::Wait);
        }
        let steps: Vec<_> = (0..4).map(|_| fitting.next(&seen(1000, false, false))).collect();
        assert!(steps.contains(&Step::Resize), "{steps:?}");

        let visits = Visits::default();
        assert!(!visits.is_leaving_fullscreen());
        *visits.left_fullscreen() = Some(Instant::now());
        assert!(visits.is_leaving_fullscreen());
        *visits.left_fullscreen() = Instant::now().checked_sub(LEAVES_WITHIN);
        assert!(!visits.is_leaving_fullscreen());
    }

    #[test]
    fn a_recording_stands_in_the_middle_of_the_screen_that_was_checked() {
        let second = PhysicalRect { position: PhysicalPosition::new(2560, 100), size: PhysicalSize::new(1920, 1032) };
        assert_eq!(centred(second, WANTED, PhysicalSize::new(1016, 709), PhysicalSize::new(1000, 700)), PhysicalPosition::new(2872, 211));
    }

    fn app(dir: &TempDir) -> tauri::App<MockRuntime> {
        let app = mock_app();
        app.manage(Feed::default());
        app.manage(demo::Demo::default());
        app.manage(Visits::default());
        app.manage(AppState::new(dir.path().join("stackmooa.db")));
        WebviewWindowBuilder::new(&app, LABEL, WebviewUrl::default()).build().unwrap();
        app
    }

    #[test]
    fn the_size_of_a_recording_is_not_remembered_as_the_place_of_the_person() {
        let dir = TempDir::new();
        let app = app(&dir);
        let window = app.get_webview_window(LABEL).unwrap();
        let visits = app.state::<Visits>();
        // It has the size and the place already, so nothing changes it in the background.
        {
            let mut shape = visits.shape.lock().unwrap();
            (shape.size, shape.position) = (WANTED, PhysicalPosition::new(320, 116));
        }
        let now = Place::of(&shape::of(&window.as_ref().window())).unwrap();
        let moved = || on_event(&window.as_ref().window(), &WindowEvent::Resized(WANTED));
        start_recording(&window, WANTED, PhysicalRect { position: PhysicalPosition::new(0, 0), size: PhysicalSize::new(1920, 1032) });
        moved();
        assert_eq!(*visits.place(), None);
        end_recording(app.handle());
        assert!(!visits.is_recording.load(Ordering::SeqCst));
        moved();
        assert_eq!(*visits.place(), Some(now));
        app.state::<AppState>().close();
    }

    #[test]
    fn hiding_or_minimizing_the_window_pauses_the_demo() {
        let dir = TempDir::new();
        let app = app(&dir);
        let window = app.get_webview_window(LABEL).unwrap().as_ref().window();
        // The app has said before that it stays open, so closing does not send a notification of the operating system.
        still_open::first_close(&app.state::<AppState>().store().unwrap()).unwrap();
        let is_playing = || demo::control(app.handle(), DemoAction::Play).unwrap().playing;
        let was_paused = || demo::tests::is_paused(app.handle());
        demo::start(app.handle(), "normal", false).unwrap();
        close(&window);
        assert!(was_paused(), "hidden");
        assert!(is_playing() && !was_paused());
        rest(app.handle(), false, true);
        assert!(!was_paused(), "it is still on the screen");
        app.state::<Visits>().shape.lock().unwrap().is_minimized = true;
        on_event(&window, &WindowEvent::Resized(PhysicalSize::default()));
        assert!(was_paused(), "minimized");
        app.state::<AppState>().close();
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

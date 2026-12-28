//! A trial, not the app: one small window at the edge of the screen in several ways.
//! It is driven by lines on stdin and answers with `<milliseconds since 1970> <words>` on stdout.
mod draw;
mod native;

use std::io::{BufRead, Write};
use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder, image::Image, tray::TrayIconBuilder};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use winsafe::{self as w, co};

type Any<T = ()> = Result<T, Box<dyn std::error::Error>>;

#[derive(Default)]
struct State {
    native: Mutex<Option<native::Ring>>,
    /// What the held key shows: alive, asleep, gone, native
    held: Mutex<String>,
    /// What the page of the large window has said about itself
    page: Mutex<Vec<String>>,
}

pub fn note(what: &str) {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64() * 1000.0;
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{now:.3} {what}");
    let _ = out.flush();
}

#[tauri::command(rename = "note")]
fn note_from_page(state: tauri::State<'_, State>, what: String) {
    note(&what);
    if let Ok(mut page) = state.page.lock() { page.push(what); }
}

fn page_said(app: &AppHandle, what: &str, at_most: Duration) -> bool {
    let end = Instant::now() + at_most;
    while Instant::now() < end {
        if app.state::<State>().page.lock().is_ok_and(|page| page.iter().any(|one| one == what)) { return true; }
        std::thread::sleep(Duration::from_millis(2));
    }
    false
}

/// The large window as the app makes it, but out of sight. Its own colour is loud: whoever sees it has seen an unpainted window.
fn make_large(app: &AppHandle) -> Any {
    if let Ok(mut page) = app.state::<State>().page.lock() { page.clear(); }
    WebviewWindowBuilder::new(app, "main", WebviewUrl::App("large.html".into())).title("corner-main").decorations(false)
        .background_color(tauri::window::Color(255, 0, 255, 255)).inner_size(900.0, 600.0).position(60.0, 40.0).visible(false).focused(false).build()?;
    Ok(())
}

/// The drawn card stays until the page has painted, and until it has painted once more where people see it.
fn hand_over(app: &AppHandle) -> Any {
    let state = app.state::<State>();
    note(&format!("handover begins, painted out of sight: {}", page_said(app, "large painted", Duration::from_secs(10))));
    let window = app.get_webview_window("main").ok_or("no window")?;
    if let Ok(mut page) = state.page.lock() { page.retain(|one| one != "large shown"); }
    AsRef::<tauri::Webview>::as_ref(&window).show()?;
    window.show()?;
    window.set_focus()?;
    window.eval("shown()")?;
    note(&format!("handover, painted in sight: {}", page_said(app, "large shown", Duration::from_secs(5))));
    // Windows 11 fades a window in for about 200 ms. The page has long painted by then, but nobody sees it yet.
    std::thread::sleep(Duration::from_millis(300));
    if let Some(ring) = &*state.native.lock().map_err(|_| "lock")? { ring.card(false, false); }
    Ok(())
}

fn place(window: &WebviewWindow, width: u32, height: u32) -> Any {
    let screen = window.primary_monitor()?.ok_or("no screen")?;
    let (width, height, edge) = (draw::px(width, screen.scale_factor() as f32), draw::px(height, screen.scale_factor() as f32), draw::px(16, screen.scale_factor() as f32) as i32);
    let area = screen.work_area();
    let (right, bottom) = (area.position.x + area.size.width as i32 - edge, area.position.y + area.size.height as i32 - edge);
    window.set_size(PhysicalSize::new(width, height))?;
    window.set_position(PhysicalPosition::new(right - width as i32, bottom - height as i32))?;
    Ok(())
}

fn open(app: &AppHandle, label: &str, page: &str, size: (u32, u32), is_seen: bool) -> Any<WebviewWindow> {
    let mut builder = WebviewWindowBuilder::new(app, label, WebviewUrl::App(page.into()))
        .title(format!("corner-{label}")).decorations(false).shadow(false).transparent(true).resizable(false)
        .always_on_top(true).skip_taskbar(true).focusable(false).focused(false).visible(false)
        .inner_size(f64::from(size.0), f64::from(size.1));
    if let Ok(more) = std::env::var("CORNER_BROWSER_ARGS") { builder = builder.additional_browser_args(&more); }
    let window = builder.build()?;
    place(&window, size.0, size.1)?;
    if is_seen { window.show()?; }
    Ok(window)
}

fn hold(app: &AppHandle, is_down: bool) -> Any {
    let state = app.state::<State>();
    let how = state.held.lock().map_err(|_| "lock")?.clone();
    note(if is_down { "key down" } else { "key up" });
    if how == "native" {
        if let Some(ring) = &*state.native.lock().map_err(|_| "lock")? { ring.card(is_down, false); }
        return Ok(());
    }
    if how == "gone" {
        // Windows are made off the main thread, as the app does it.
        let app = app.clone();
        std::thread::spawn(move || {
            let done: Any = (|| {
                if is_down { open(&app, "card", "card.html", draw::CARD, true)?; } else if let Some(card) = app.get_webview_window("card") { card.destroy()?; }
                Ok(())
            })();
            if let Err(error) = done { note(&format!("hold failed: {error}")); }
        });
        return Ok(());
    }
    let card = app.get_webview_window("card").ok_or("no card")?;
    let page: &tauri::Webview = card.as_ref();
    if is_down {
        if how == "asleep" { page.show()?; }
        card.show()?;
    } else {
        card.hide()?;
        if how == "asleep" { page.hide()?; }
    }
    Ok(())
}

/// Everything the app can learn about the person without unsafe code of its own.
fn sense() -> Any<String> {
    let idle = (w::GetTickCount64() as u32).wrapping_sub(w::GetLastInputInfo()?.dwTime);
    let mut full = "nothing in front".to_owned();
    if let Some(front) = w::HWND::GetForegroundWindow() {
        let screen = front.MonitorFromWindow(co::MONITOR::DEFAULTTONEAREST);
    
        let info = screen.GetMonitorInfo()?;
        let (own, whole) = (front.GetWindowRect()?, info.rcMonitor);
        let covers = own.left <= whole.left && own.top <= whole.top && own.right >= whole.right && own.bottom >= whole.bottom;
        full = format!("front={} covers={covers}", front.GetClassName().unwrap_or_default());
    }
    let shell = rightkit_presence::activity::sample("corner");
    let quiet = wnf::BorrowedState::<u32>::from_state_name(wnf::StateName::from_opaque_value(0x0D83_063E_A3BF_1C75)).get();
    Ok(format!("idle={idle} {full} shell(full={:?} quiet={:?} locked={:?}) quiet-hours={quiet:?}", shell.fullscreen, shell.do_not_disturb, shell.screen_locked))
}

fn grow_window(app: &AppHandle) -> Any {
    let card = app.get_webview_window("card").ok_or("no card")?;
    let started = Instant::now();
    let mut steps = 0;
    loop {
        let part = (started.elapsed().as_secs_f64() / 0.26).min(1.0);
        let eased = 1.0 - (1.0 - part).powi(3);
        place(&card, 64 + (316.0 * eased) as u32, 64 + (176.0 * eased) as u32)?;
        steps += 1;
        if part >= 1.0 { break; }
        std::thread::sleep(Duration::from_millis(15));
    }
    note(&format!("grown in {steps} steps"));
    Ok(())
}

/// Cuts the window to a circle, so that what is outside of it belongs to the program below.
fn cut(title: &str, inset: i32, size: i32) -> Any {
    let window = w::HWND::FindWindow(None, Some(title))?.ok_or("no window")?;
    // CreateRoundRectRgn of winsafe 0.0.29 hands over the top as the bottom, so the circle is put together from its rows.
    let mut region = w::HRGN::CreateRectRgn(w::RECT::default())?;
    let round = f64::from(size - 2 * inset) / 2.0;
    for row in inset..size - inset {
        let away = f64::from(row) + 0.5 - f64::from(size) / 2.0;
        let half = (round * round - away * away).max(0.0).sqrt().ceil() as i32;
        let line = w::HRGN::CreateRectRgn(w::RECT { left: size / 2 - half, top: row, right: size / 2 + half, bottom: row + 1 })?;
        let so_far = w::HRGN::CreateRectRgn(w::RECT::default())?;
        so_far.CombineRgn(&region, &line, co::RGN::OR)?;
        region = so_far;
    }
    window.SetWindowRgn(&region, true)?;
    let _ = region.leak(); // Windows owns it now.
    Ok(())
}

fn obey(app: &AppHandle, line: &str) -> Any {
    let words: Vec<&str> = line.split_whitespace().collect();
    let state = app.state::<State>();
    match words.as_slice() {
        ["web"] => { open(app, "ring", "ring.html", (draw::RING, draw::RING), true)?; }
        ["web-beat", rate, smooth] => app.get_webview_window("ring").ok_or("no ring")?.eval(format!("beat({rate},{})", *smooth == "smooth"))?,
        ["native"] => {
            let (ready, comes) = mpsc::channel();
            native::Ring::start(app.clone(), ready);
            *state.native.lock().map_err(|_| "lock")? = Some(comes.recv_timeout(Duration::from_secs(10))?);
        }
        ["native-beat", rate, smooth] => state.native.lock().map_err(|_| "lock")?.as_ref().ok_or("no ring")?.beat(rate.parse()?, *smooth == "smooth"),
        ["native-card", how] => state.native.lock().map_err(|_| "lock")?.as_ref().ok_or("no ring")?.card(*how != "shut", *how == "grow"),
        ["main"] => { WebviewWindowBuilder::new(app, "main", WebviewUrl::App("main.html".into())).title("corner-main").inner_size(900.0, 600.0).position(0.0, 0.0).focused(false).build()?; }
        ["large"] => make_large(app)?,
        ["hand-over"] => hand_over(app)?,
        ["hide", label] => { let window = app.get_webview_window(label).ok_or("no window")?; window.hide()?; AsRef::<tauri::Webview>::as_ref(&window).hide()?; }
        ["drop", label] => app.get_webview_window(label).ok_or("no window")?.destroy()?,
        ["card", page, seen] => { open(app, "card", &format!("card.html{}", if *page == "small" { "#small" } else { "" }), draw::CARD, *seen == "seen")?; }
        ["grow-inside"] => app.get_webview_window("card").ok_or("no card")?.eval("grow()")?,
        ["fill"] => { let card = app.get_webview_window("card").ok_or("no card")?; card.eval("fill()")?; place(&card, 64, 64)?; }
        ["grow-window"] => grow_window(app)?,
        ["cut", title, inset, size] => cut(title, inset.parse()?, size.parse()?)?,
        ["let-through", label, yes] => app.get_webview_window(label).ok_or("no window")?.set_ignore_cursor_events(*yes == "yes")?,
        ["hold", how] => { *state.held.lock().map_err(|_| "lock")? = (*how).to_owned(); }
        ["keys", keys @ ..] => for key in keys {
            let done = app.global_shortcut().register(*key);
            note(&format!("key {key}: {}", done.map_or_else(|error| format!("REFUSED {error}"), |()| "free".into())));
        },
        ["free-keys"] => app.global_shortcut().unregister_all()?,
        ["sense"] => note(&format!("sense {}", sense()?)),
        ["quit"] => app.exit(0),
        _ => return Err(format!("unknown: {line}").into()),
    }
    Ok(())
}

fn main() -> Any {
    let shortcuts = tauri_plugin_global_shortcut::Builder::new().with_handler(|app, _, event| {
        if let Err(error) = hold(app, event.state() == ShortcutState::Pressed) { note(&format!("hold failed: {error}")); }
    });
    tauri::Builder::default()
        .plugin(shortcuts.build())
        .manage(State::default())
        .invoke_handler(tauri::generate_handler![note_from_page])
        .setup(|app| {
            TrayIconBuilder::new().icon(Image::new_owned([0x1d, 0x9a, 0x8f, 0xff].repeat(256), 16, 16)).tooltip("corner").build(app)?;
            let app = app.handle().clone();
            std::thread::spawn(move || {
                note("ready");
                for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                    match obey(&app, &line) { Ok(()) => note(&format!("done {line}")), Err(error) => note(&format!("FAILED {line}: {error}")) }
                }
                app.exit(0);
            });
            Ok(())
        })
        .build(tauri::generate_context!())?
        // Without a window the app goes on.
        .run(|_, event| if let tauri::RunEvent::ExitRequested { api, code: None, .. } = event { api.prevent_exit(); });
    Ok(())
}

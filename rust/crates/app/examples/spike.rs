//! M0 spike: transparent overlay window driven through Win32, a global hotkey, and a
//! tokio task streaming text into a GPUI view. Prints a timeline the harness checks.
use std::time::{Duration, Instant};

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::*;
use gpui_kit::*;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
fn log(msg: impl AsRef<str>) {
    let t = START.get_or_init(Instant::now).elapsed().as_secs_f32();
    println!("[{t:6.2}] {}", msg.as_ref());
}

struct Overlay {
    text: SharedString,
    input: Entity<InputState>,
}

impl Render for Overlay {
    fn render(&mut self, _: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().px(px(14.)).py(px(10.)).child(
            v_flex()
                .size_full()
                .rounded(px(20.))
                .bg(rgb(0x0e1018))
                .border_1()
                .border_color(rgba(0xffffff24))
                .p(px(16.))
                .gap(px(10.))
                .text_color(rgb(0xf4f6fb))
                .child(div().text_size(px(14.)).child(self.text.clone()))
                .child(Input::new(&self.input)),
        )
    }
}

fn hwnd_of(window: &Window) -> Option<isize> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}

#[cfg(windows)]
mod win {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::*;
    pub fn hwnd(h: isize) -> HWND {
        HWND(h as *mut core::ffi::c_void)
    }
    pub fn hide(h: isize) {
        unsafe {
            let _ = ShowWindow(hwnd(h), SW_HIDE);
        }
    }
    pub fn show_no_activate(h: isize) {
        unsafe {
            let _ = ShowWindow(hwnd(h), SW_SHOWNOACTIVATE);
            let _ = SetWindowPos(hwnd(h), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }
    pub fn set_bounds(h: isize, x: i32, y: i32, w: i32, height: i32) {
        unsafe {
            let _ = SetWindowPos(hwnd(h), Some(HWND_TOPMOST), x, y, w, height, SWP_NOACTIVATE);
        }
    }
    pub fn visible(h: isize) -> bool {
        unsafe { IsWindowVisible(hwnd(h)).as_bool() }
    }
    pub fn foreground() -> isize {
        unsafe { GetForegroundWindow().0 as isize }
    }
    pub fn rect(h: isize) -> (i32, i32, i32, i32) {
        let mut r = windows::Win32::Foundation::RECT::default();
        unsafe {
            let _ = GetWindowRect(hwnd(h), &mut r);
        }
        (r.left, r.top, r.right - r.left, r.bottom - r.top)
    }
}

fn main() {
    log("start");
    let (tx, rx) = async_channel::unbounded::<String>();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async move {
            tokio::time::sleep(Duration::from_secs(6)).await;
            let mut full = String::new();
            for word in "Streamed from a tokio task into the GPUI view.".split(' ') {
                full.push_str(word);
                full.push(' ');
                tx.send(full.clone()).await.ok();
                tokio::time::sleep(Duration::from_millis(120)).await;
            }
        });
    });

    gpui_kit::application().with_quit_mode(QuitMode::Explicit).run(move |cx: &mut App| {
        gpui_kit::init(cx);
        Theme::change(ThemeMode::Dark, None, cx);

        let manager = global_hotkey::GlobalHotKeyManager::new().expect("hotkey manager");
        let hotkey = global_hotkey::hotkey::HotKey::new(
            Some(global_hotkey::hotkey::Modifiers::CONTROL | global_hotkey::hotkey::Modifiers::SHIFT),
            global_hotkey::hotkey::Code::Backslash,
        );
        match manager.register(hotkey) {
            Ok(()) => log("hotkey Ctrl+Shift+\\ registered"),
            Err(e) => log(format!("hotkey register failed: {e}")),
        }
        Box::leak(Box::new(manager));

        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(point(px(540.), px(32.)), size(px(840.), px(160.))))),
            titlebar: None,
            focus: false,
            show: true,
            kind: WindowKind::PopUp,
            is_movable: false,
            is_resizable: false,
            window_background: WindowBackgroundAppearance::Transparent,
            ..Default::default()
        };
        let before = {
            #[cfg(windows)]
            {
                win::foreground()
            }
        };
        let (handle, view) = gpui_kit::open_window(options, cx, |window, cx| {
            let input = cx.new(|cx| InputState::new(window, cx).placeholder("Ask anything about your screen…"));
            cx.new(|_| Overlay { text: "Overlay spike: waiting".into(), input })
        })
        .expect("open overlay");
        let hwnd = handle
            .update(cx, |_, window, cx| {
                gpui_kit::base::Root::update(window, cx, |root, _, cx| {
                    root.style().background = Some(transparent_black().into());
                    cx.notify();
                });
                hwnd_of(window)
            })
            .ok()
            .flatten()
            .expect("hwnd");
        #[cfg(windows)]
        log(format!(
            "overlay hwnd {hwnd:#x} visible={} rect={:?} foreground_changed={}",
            win::visible(hwnd),
            win::rect(hwnd),
            win::foreground() != before
        ));

        // Hotkey events: poll the crossbeam receiver on the GPUI executor.
        let hk_view = view.clone();
        cx.spawn(async move |cx| {
            let receiver = global_hotkey::GlobalHotKeyEvent::receiver();
            loop {
                while let Ok(event) = receiver.try_recv() {
                    log(format!("hotkey event {:?}", event.state));
                    hk_view.update(cx, |v, cx| {
                        v.text = format!("Hotkey received: {:?}", event.state).into();
                        cx.notify();
                    });
                }
                cx.background_executor().timer(Duration::from_millis(30)).await;
            }
        })
        .detach();

        // Streaming text from tokio.
        let stream_view = view.clone();
        cx.spawn(async move |cx| {
            while let Ok(text) = rx.recv().await {
                stream_view.update(cx, |v, cx| {
                    v.text = text.into();
                    cx.notify();
                });
            }
            log("stream done");
        })
        .detach();

        // Window timeline through Win32.
        cx.spawn(async move |cx| {
            let wait = |ms| cx.background_executor().timer(Duration::from_millis(ms));
            wait(2000).await;
            #[cfg(windows)]
            {
                win::hide(hwnd);
                log(format!("hidden visible={}", win::visible(hwnd)));
                wait(1500).await;
                win::show_no_activate(hwnd);
                log(format!("reshown visible={} foreground_is_overlay={}", win::visible(hwnd), win::foreground() == hwnd));
                wait(1500).await;
                win::set_bounds(hwnd, 300, 300, 840, 260);
                log(format!("moved rect={:?}", win::rect(hwnd)));
            }
            wait(12000).await;
            log("quit");
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
}

//! The icon by the clock, so that closing the window can leave the music on.

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle, Emitter, Manager, Webview, WebviewWindow};

use crate::window_state::WindowState;

pub const ID: &str = "main";

pub fn create(app: &App) -> tauri::Result<()> {
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    let menu = Menu::with_items(
        app,
        &[
            &item("show", "Show Kaiser")?,
            &item("toggle", "Play or pause")?,
            &item("next", "Next")?,
            &item("previous", "Previous")?,
            &PredefinedMenuItem::separator(app)?,
            &item("quit", "Quit")?,
        ],
    )?;
    let mut tray = TrayIconBuilder::with_id(ID)
        .tooltip("Kaiser")
        .menu(&menu)
        // A left click brings the window back; the menu is on the right one.
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show(app),
            "quit" => {
                if let Some(window) = app.try_state::<WindowState>() {
                    window.save();
                }
                app.exit(0);
            }
            // The page plays the music, so it is told what was asked.
            other => {
                let _ = app.emit("tray", other);
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

/// Closes the window to the tray.
pub fn hide(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
        rest(&window, true);
    }
}

pub fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        rest(&window, false);
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// A hidden window still draws its page unless the webview is hidden too.
fn rest(window: &WebviewWindow, resting: bool) {
    let webview: &Webview = window.as_ref();
    let _ = if resting {
        webview.hide()
    } else {
        webview.show()
    };
    #[cfg(windows)]
    let _ = window.with_webview(move |platform| memory_use(&platform, resting));
}

/// Asks WebView2 to give up what it can while nobody is looking. Scripts and
/// sound carry on. Older runtimes have no such setting.
#[cfg(windows)]
fn memory_use(webview: &tauri::webview::PlatformWebview, low: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
        ICoreWebView2_19,
    };
    use windows_core::Interface;

    let level = if low {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
    } else {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
    };
    // SAFETY: the controller is alive, and this runs on the thread that made it.
    unsafe {
        let core = webview.controller().CoreWebView2();
        if let Ok(core) = core.and_then(|core| core.cast::<ICoreWebView2_19>()) {
            let _ = core.SetMemoryUsageTargetLevel(level);
        }
    }
}

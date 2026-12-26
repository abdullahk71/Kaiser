//! The page lists output devices itself, but the webview gives them no names
//! until the page is allowed the microphone. It is allowed here, without
//! asking, the first time a list is wanted. The page never opens it.

use tauri::WebviewWindow;

#[tauri::command]
pub async fn name_outputs(window: WebviewWindow) -> Result<(), String> {
    #[cfg(windows)]
    {
        let origin = window
            .url()
            .map_err(|e| e.to_string())?
            .origin()
            .ascii_serialization();
        let (done, told) = tokio::sync::oneshot::channel();
        window
            .with_webview(move |platform| {
                if let Err(error) = allow(&platform, &origin, done) {
                    eprintln!("output devices stay unnamed: {error}");
                }
            })
            .map_err(|e| e.to_string())?;
        // An error means it could not be asked, which was said above.
        let _ = told.await;
    }
    #[cfg(not(windows))]
    let _ = window;
    Ok(())
}

#[cfg(windows)]
fn allow(
    webview: &tauri::webview::PlatformWebview,
    origin: &str,
    done: tokio::sync::oneshot::Sender<()>,
) -> windows_core::Result<()> {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_PERMISSION_KIND_MICROPHONE, COREWEBVIEW2_PERMISSION_STATE_ALLOW,
        ICoreWebView2_13, ICoreWebView2Profile4,
    };
    use webview2_com::SetPermissionStateCompletedHandler;
    use windows_core::{HSTRING, Interface, PCWSTR};

    let origin = HSTRING::from(origin);
    let handler = SetPermissionStateCompletedHandler::create(Box::new(move |result| {
        let _ = done.send(());
        result
    }));
    // SAFETY: the controller is alive, this runs on the thread that made it,
    // and `origin` outlives the call that reads it.
    unsafe {
        webview
            .controller()
            .CoreWebView2()?
            .cast::<ICoreWebView2_13>()?
            .Profile()?
            .cast::<ICoreWebView2Profile4>()?
            .SetPermissionState(
                COREWEBVIEW2_PERMISSION_KIND_MICROPHONE,
                PCWSTR(origin.as_ptr()),
                COREWEBVIEW2_PERMISSION_STATE_ALLOW,
                &handler,
            )
    }
}

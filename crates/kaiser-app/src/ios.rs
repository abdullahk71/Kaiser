//! What iOS has to be told. That this app plays music, or its sound is silenced
//! by the ring switch and stops when the screen goes off; the other half of this
//! is `Info.ios.plist`, which asks to play in the background. And that the page
//! looks after the notch itself.

use objc2::msg_send;
use objc2::runtime::{AnyClass, AnyObject};
use objc2_foundation::{NSError, NSString};

#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {
    static AVAudioSessionCategoryPlayback: &'static NSString;
}

pub fn play_as_music() {
    let Some(class) = AnyClass::get(c"AVAudioSession") else {
        return;
    };
    // SAFETY: the signatures are those of `AVAudioSession`, and a null pointer
    // is how it is told that no error is wanted back.
    let done: bool = unsafe {
        let session: *mut AnyObject = msg_send![class, sharedInstance];
        msg_send![
            session,
            setCategory: AVAudioSessionCategoryPlayback,
            error: std::ptr::null_mut::<*mut NSError>(),
        ]
    };
    if !done {
        eprintln!("could not set up the sound for music");
    }
}

/// The page keeps clear of the notch and the bar at the bottom by itself. If the
/// system shrinks it to fit between them as well, a blank strip is left.
pub fn fill_the_screen(window: &tauri::WebviewWindow) {
    // `UIScrollViewContentInsetAdjustmentNever`
    const NEVER: isize = 2;
    let done = window.with_webview(|webview| {
        let view: *mut AnyObject = webview.inner().cast();
        // SAFETY: `inner` is the `WKWebView`, which has a `UIScrollView`, and
        // this is run on the main thread.
        unsafe {
            let scroll: *mut AnyObject = msg_send![view, scrollView];
            let _: () = msg_send![scroll, setContentInsetAdjustmentBehavior: NEVER];
        }
    });
    if let Err(error) = done {
        eprintln!("could not fill the screen: {error}");
    }
}

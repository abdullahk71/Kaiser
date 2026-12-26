//! What iOS has to be told: that this app plays music. Otherwise its sound is
//! silenced by the ring switch and stops when the screen goes off. The other
//! half of this is `Info.ios.plist`, which asks to play in the background.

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

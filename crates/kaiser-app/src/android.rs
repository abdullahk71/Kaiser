//! The parts of Android that the rest of the app cannot reach by itself.
//!
//! It keeps its trusted certificates behind Java, so the library that checks
//! them has to be handed the app before the first connection is made. It has no
//! program to hand a web address to, so `MainActivity` opens those. And when the
//! app is swiped away, `CarryOnService` plays the rest of the queue in a process
//! of its own, with no Tauri in it, asking here where each song is.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use jni::errors::ThrowRuntimeExAndDefault;
use jni::objects::{JByteArray, JObject, JString};
use jni::sys::jlong;
use jni::{Env, EnvUnowned};
use kaiser_api::Client;
use kaiser_api::offline::Offline;
use tauri::{AppHandle, Manager};

static APP: OnceLock<AppHandle> = OnceLock::new();
/// Where the app keeps its files.
static DIRECTORY: OnceLock<PathBuf> = OnceLock::new();

/// What the process of `CarryOnService` has of the app.
static CARRIED: OnceLock<Carried> = OnceLock::new();

struct Carried {
    client: Client,
    offline: PathBuf,
}

pub fn remember(app: &AppHandle, directory: &Path) {
    // Set once; a second window would belong to the same app.
    let _ = APP.set(app.clone());
    let _ = DIRECTORY.set(directory.to_path_buf());
}

/// Opens an address in the phone's browser. The way from here to `MainActivity`
/// is through the page, which holds what it offers.
pub fn browse(url: &str) -> io::Result<()> {
    let window = APP
        .get()
        .and_then(|app| app.get_webview_window("main"))
        .ok_or_else(|| io::Error::other("the window is not there"))?;
    let url = serde_json::to_string(url)?;
    window
        .eval(format!("window.KaiserPhone.browse({url})"))
        .map_err(io::Error::other)
}

fn trust(env: &mut Env, context: JObject) -> jni::errors::Result<()> {
    rustls_platform_verifier::android::init_with_env(env, context)
}

/// `MainActivity.trustPhone`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kaiser_player_MainActivity_trustPhone<'local>(
    mut env: EnvUnowned<'local>,
    _activity: JObject<'local>,
    context: JObject<'local>,
) {
    env.with_env(|env| trust(env, context))
        .resolve::<ThrowRuntimeExAndDefault>();
}

/// `MainActivity.dataDirectory`: where the app keeps its files, or nothing.
/// Asked while the activity is being destroyed, when asking Tauri would wait on
/// the very thread that asks, so it is kept from the start.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kaiser_player_MainActivity_dataDirectory<'local>(
    mut env: EnvUnowned<'local>,
    _activity: JObject<'local>,
) -> JString<'local> {
    let directory = DIRECTORY
        .get()
        .map(|directory| directory.to_string_lossy().into_owned())
        .unwrap_or_default();
    env.with_env(|env| env.new_string(directory))
        .resolve::<ThrowRuntimeExAndDefault>()
}

/// `MainActivity.knownStream`: what the app has already looked up about where a
/// song is, as JSON, or nothing. It asks nobody, so the main thread may call it.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kaiser_player_MainActivity_knownStream<'local>(
    mut env: EnvUnowned<'local>,
    _activity: JObject<'local>,
    video_id: JString<'local>,
) -> JString<'local> {
    env.with_env(|env| {
        let video_id = video_id.try_to_string(env)?;
        let stream = APP
            .get()
            .and_then(|app| app.state::<Client>().known_stream(&video_id))
            .and_then(|stream| serde_json::to_string(&stream).ok());
        env.new_string(stream.unwrap_or_default())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `CarryOnService.nativeStart`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kaiser_player_CarryOnService_nativeStart<'local>(
    mut env: EnvUnowned<'local>,
    _service: JObject<'local>,
    context: JObject<'local>,
    directory: JString<'local>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let directory = PathBuf::from(directory.try_to_string(env)?);
        if CARRIED.get().is_some() {
            return Ok(());
        }
        trust(env, context)?;
        if let Ok(client) = Client::new() {
            client.keep_visitor_in(directory.join("visitor.json"));
            let _ = CARRIED.set(Carried {
                client,
                offline: directory.join("offline"),
            });
        }
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// `CarryOnService.nativeKeep`: what `knownStream` gave the app's process.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kaiser_player_CarryOnService_nativeKeep<'local>(
    mut env: EnvUnowned<'local>,
    _service: JObject<'local>,
    video_id: JString<'local>,
    stream: JString<'local>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let video_id = video_id.try_to_string(env)?;
        let stream = stream.try_to_string(env)?;
        if let Some(carried) = CARRIED.get()
            && let Ok(stream) = serde_json::from_str(&stream)
        {
            carried.client.keep_stream(&video_id, stream);
        }
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

/// The file of a song that is on the device, or nothing for one to be streamed,
/// once it is known where from.
fn source(video_id: &str) -> Result<String, String> {
    let carried = CARRIED.get().ok_or("the player was not set up")?;
    // Read anew each time: the app may have downloaded more since.
    if let Some(path) = Offline::open(carried.offline.clone()).path(video_id) {
        return Ok(path.to_string_lossy().into_owned());
    }
    tauri::async_runtime::block_on(carried.client.stream(video_id))
        .map(|_| String::new())
        .map_err(|error| error.to_string())
}

/// `CarryOnService.nativeSource`: the file of a song, nothing if it is to be
/// streamed, or `!` and why it cannot be had. It waits on the network, so it is
/// called off the main thread.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kaiser_player_CarryOnService_nativeSource<'local>(
    mut env: EnvUnowned<'local>,
    _service: JObject<'local>,
    video_id: JString<'local>,
) -> JString<'local> {
    env.with_env(|env| {
        let video_id = video_id.try_to_string(env)?;
        env.new_string(source(&video_id).unwrap_or_else(|error| format!("!{error}")))
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// The length of the whole file in eight bytes, then up to `length` bytes of it
/// from `start`.
fn piece(video_id: &str, start: u64, length: u64) -> Option<Vec<u8>> {
    let client = &CARRIED.get()?.client;
    let chunk = tauri::async_runtime::block_on(client.audio(video_id, start, length)).ok()?;
    (chunk.start == start).then(|| [&chunk.total.to_be_bytes()[..], &chunk.bytes].concat())
}

/// `CarryOnService.nativePiece`: part of a streamed song, as `piece` lays it out,
/// or nothing at all. Android's player would read the whole file in one request,
/// which YouTube slows to a crawl, so it is fed pieces, as downloads are.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kaiser_player_CarryOnService_nativePiece<'local>(
    mut env: EnvUnowned<'local>,
    _service: JObject<'local>,
    video_id: JString<'local>,
    start: jlong,
    length: jlong,
) -> JByteArray<'local> {
    env.with_env(|env| {
        let video_id = video_id.try_to_string(env)?;
        let bytes = piece(&video_id, start as u64, length as u64);
        env.byte_array_from_slice(&bytes.unwrap_or_default())
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// `CarryOnService.nativeForget`: the address it got did not play.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kaiser_player_CarryOnService_nativeForget<'local>(
    mut env: EnvUnowned<'local>,
    _service: JObject<'local>,
    video_id: JString<'local>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let video_id = video_id.try_to_string(env)?;
        if let Some(carried) = CARRIED.get() {
            carried.client.forget_stream(&video_id);
        }
        Ok(())
    })
    .resolve::<ThrowRuntimeExAndDefault>();
}

//! Discord Rich Presence: telling the Discord app on this computer what is
//! playing.
//!
//! Discord listens on a local pipe. A message is an opcode and a length, both
//! little endian `u32`, followed by JSON. After a handshake naming a Discord
//! application, `SET_ACTIVITY` sets what the profile shows, and closing the
//! pipe takes it down again.

use std::io;
use std::time::Duration;

use serde::Deserialize;
use serde_json::{Value, json};
use tauri::State;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::Mutex;

const HANDSHAKE: u32 = 0;
const FRAME: u32 = 1;
const CLOSE: u32 = 2;
const PING: u32 = 3;
const PONG: u32 = 4;

/// Discord's activity types that a program on this computer may set: playing,
/// listening, watching and competing.
const KINDS: [u8; 4] = [0, 2, 3, 5];
const LISTENING: u8 = 2;
/// Longest wording Discord takes for a button.
const LONGEST_LABEL: usize = 32;
/// What the status is headed with, whatever the application is called.
const NAME: &str = "Kaiser";
const SITE: &str = "https://music.youtube.com";
/// The second button. Discord sets both side by side and lets them run off the
/// card when they are long, so this and the song's button are kept short.
const SUPPORT: &str = "Support creator";
/// Where it leads.
const CREATOR: &str = "https://github.com/abdullahk71/Kaiser";
const PATIENCE: Duration = Duration::from_secs(5);
const LARGEST_REPLY: u32 = 1 << 20;

trait Pipe: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Pipe for T {}

struct Connection {
    client_id: String,
    pipe: Box<dyn Pipe>,
}

/// The connection to Discord, opened when first needed.
#[derive(Default)]
pub struct Discord(Mutex<Option<Connection>>);

/// What to show. The page has already put the words together as the user
/// wants them.
#[derive(Debug, Deserialize)]
pub struct Playing {
    video_id: String,
    artist_id: Option<String>,
    album_id: Option<String>,
    /// Whether the title, artist and cover can be clicked.
    links: bool,
    /// Whether to add the button to the creator's page.
    support: bool,
    /// First and second line of text; an empty one is left out.
    details: String,
    state: String,
    /// Goes with the cover.
    hover: String,
    /// Address of the cover.
    art: Option<String>,
    /// Wording of the link to the song; without it there is no link.
    button: Option<String>,
    /// When the song would have started had it played without a pause, and
    /// when it ends. Seconds since 1970; absent for no time bar.
    start: Option<u64>,
    end: Option<u64>,
    kind: u8,
    /// What a member list shows: the application's name (0), the second line
    /// (1) or the first (2).
    status: u8,
}

#[derive(Debug)]
enum Failure {
    /// The pipe broke or went quiet; a new one may work.
    Gone(io::Error),
    /// Discord answered, and said no.
    Refused(String),
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self::Gone(error)
    }
}

impl Failure {
    fn message(self) -> String {
        match self {
            Self::Gone(error) => format!("Lost the connection to Discord: {error}"),
            Self::Refused(why) => format!("Discord said: {why}"),
        }
    }
}

/// An empty `client_id` disconnects. Otherwise Discord shows `playing`, or
/// nothing if that is `None`.
#[tauri::command]
pub async fn discord_presence(
    discord: State<'_, Discord>,
    client_id: String,
    playing: Option<Playing>,
) -> Result<(), String> {
    let mut slot = discord.0.lock().await;
    if client_id.is_empty() {
        *slot = None;
        return Ok(());
    }
    if !client_id.bytes().all(|b| b.is_ascii_digit()) {
        return Err("An Application ID is digits only.".into());
    }
    let activity = playing.as_ref().map(activity);

    // A pipe kept from earlier is dead if Discord has restarted since.
    if let Some(connection) = slot.as_mut().filter(|c| c.client_id == client_id) {
        match show(&mut connection.pipe, activity.clone()).await {
            Ok(()) => return Ok(()),
            Err(Failure::Gone(_)) => {}
            Err(refused) => return Err(refused.message()),
        }
    }
    *slot = None;
    let mut pipe = connect()
        .await
        .ok_or("Discord is not running on this computer.")?;
    handshake(&mut pipe, &client_id)
        .await
        .map_err(Failure::message)?;
    show(&mut pipe, activity).await.map_err(Failure::message)?;
    *slot = Some(Connection { client_id, pipe });
    Ok(())
}

#[cfg(windows)]
async fn connect() -> Option<Box<dyn Pipe>> {
    use tokio::net::windows::named_pipe::ClientOptions;

    (0..10).find_map(|n| {
        let pipe = ClientOptions::new().open(format!(r"\\.\pipe\discord-ipc-{n}"));
        pipe.ok().map(|pipe| Box::new(pipe) as Box<dyn Pipe>)
    })
}

#[cfg(unix)]
async fn connect() -> Option<Box<dyn Pipe>> {
    let directory = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
        .iter()
        .find_map(std::env::var_os)
        .unwrap_or_else(|| "/tmp".into());
    for n in 0..10 {
        let path = std::path::Path::new(&directory).join(format!("discord-ipc-{n}"));
        if let Ok(socket) = tokio::net::UnixStream::connect(path).await {
            return Some(Box::new(socket));
        }
    }
    None
}

/// Discord wants 2 to 128 characters in a line of text.
fn line(text: &str) -> Option<String> {
    let mut line: String = text.trim().chars().take(128).collect();
    match line.chars().count() {
        0 => return None,
        1 => line.push_str(" ·"),
        _ => {}
    }
    Some(line)
}

fn activity(playing: &Playing) -> Value {
    let kind = Some(playing.kind).filter(|k| KINDS.contains(k));
    let mut activity = json!({ "name": NAME, "type": kind.unwrap_or(LISTENING) });
    let watch = format!("{SITE}/watch?v={}", playing.video_id);
    let link = |wanted: bool| (playing.links && wanted).then_some(());
    if let Some(details) = line(&playing.details) {
        activity["details"] = details.into();
        if link(true).is_some() {
            activity["details_url"] = watch.clone().into();
        }
    }
    if let Some(state) = line(&playing.state) {
        activity["state"] = state.into();
        if let Some(artist) = playing.artist_id.as_deref().filter(|_| playing.links) {
            activity["state_url"] = format!("{SITE}/channel/{artist}").into();
        }
    }
    if matches!(playing.status, 1 | 2) {
        activity["status_display_type"] = playing.status.into();
    }
    if let Some(start) = playing.start {
        activity["timestamps"] = json!({ "start": start });
        if let Some(end) = playing.end {
            activity["timestamps"]["end"] = end.into();
        }
    }
    // Discord takes two buttons at most.
    let mut buttons = Vec::new();
    let label = playing.button.as_deref().map(str::trim);
    if let Some(label) = label.filter(|l| !l.is_empty()) {
        let label: String = label.chars().take(LONGEST_LABEL).collect();
        buttons.push(json!({ "label": label, "url": watch }));
    }
    if playing.support {
        buttons.push(json!({ "label": SUPPORT, "url": CREATOR }));
    }
    if !buttons.is_empty() {
        activity["buttons"] = buttons.into();
    }
    let art = playing.art.as_deref();
    if let Some(art) = art.filter(|a| a.starts_with("https://") && a.len() <= 256) {
        activity["assets"] = json!({ "large_image": art });
        if let Some(hover) = line(&playing.hover) {
            activity["assets"]["large_text"] = hover.into();
        }
        if playing.links {
            let album = playing.album_id.as_deref();
            activity["assets"]["large_url"] = album
                .map_or(watch, |id| format!("{SITE}/browse/{id}"))
                .into();
        }
    }
    activity
}

/// The same status without the newer fields, which a Discord that does not
/// know them may refuse it all for.
fn plain(activity: &Value) -> Value {
    let mut plain = activity.clone();
    if let Some(fields) = plain.as_object_mut() {
        for name in ["name", "details_url", "state_url", "status_display_type"] {
            fields.remove(name);
        }
    }
    if let Some(assets) = plain.get_mut("assets").and_then(Value::as_object_mut) {
        assets.remove("large_url");
    }
    plain
}

async fn show(pipe: &mut (impl Pipe + ?Sized), activity: Option<Value>) -> Result<(), Failure> {
    match set_activity(pipe, activity.clone()).await {
        Err(Failure::Refused(why)) => match activity {
            Some(full) if plain(&full) != full => set_activity(pipe, Some(plain(&full))).await,
            _ => Err(Failure::Refused(why)),
        },
        other => other,
    }
}

async fn send(pipe: &mut (impl Pipe + ?Sized), opcode: u32, body: &Value) -> io::Result<()> {
    let body = body.to_string();
    let mut message = Vec::with_capacity(8 + body.len());
    message.extend(opcode.to_le_bytes());
    message.extend((body.len() as u32).to_le_bytes());
    message.extend(body.as_bytes());
    // One write: Discord drops the pipe if header and body arrive apart.
    pipe.write_all(&message).await?;
    pipe.flush().await
}

async fn receive(pipe: &mut (impl Pipe + ?Sized)) -> io::Result<(u32, Value)> {
    let opcode = pipe.read_u32_le().await?;
    let length = pipe.read_u32_le().await?;
    if length > LARGEST_REPLY {
        return Err(io::Error::other("reply too long"));
    }
    let mut body = vec![0; length as usize];
    pipe.read_exact(&mut body).await?;
    Ok((opcode, serde_json::from_slice(&body)?))
}

/// The answer to what was just sent.
async fn answer(pipe: &mut (impl Pipe + ?Sized)) -> Result<(), Failure> {
    let read = async {
        loop {
            let (opcode, body) = receive(pipe).await?;
            let why = || {
                body["data"]["message"]
                    .as_str()
                    .or(body["message"].as_str())
            };
            match opcode {
                PING => send(pipe, PONG, &body).await?,
                CLOSE => {
                    return Err(Failure::Refused(why().unwrap_or("goodbye").to_owned()));
                }
                FRAME if body["evt"] == "ERROR" => {
                    return Err(Failure::Refused(why().unwrap_or("error").to_owned()));
                }
                FRAME => return Ok(()),
                _ => {}
            }
        }
    };
    tokio::time::timeout(PATIENCE, read)
        .await
        .map_err(|_| Failure::Gone(io::ErrorKind::TimedOut.into()))?
}

async fn handshake(pipe: &mut (impl Pipe + ?Sized), client_id: &str) -> Result<(), Failure> {
    send(pipe, HANDSHAKE, &json!({ "v": 1, "client_id": client_id })).await?;
    answer(pipe).await
}

async fn set_activity(
    pipe: &mut (impl Pipe + ?Sized),
    activity: Option<Value>,
) -> Result<(), Failure> {
    let mut args = json!({ "pid": std::process::id() });
    // Leaving the activity out clears it.
    if let Some(activity) = activity {
        args["activity"] = activity;
    }
    let command = json!({ "cmd": "SET_ACTIVITY", "args": args, "nonce": nonce() });
    send(pipe, FRAME, &command).await?;
    answer(pipe).await
}

/// Only has to differ from one command to the next.
fn nonce() -> String {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song() -> Playing {
        Playing {
            video_id: "khnokW3Mw24".into(),
            artist_id: Some("UCartist".into()),
            album_id: Some("MPREb_album".into()),
            links: true,
            support: false,
            details: "A".into(),
            state: "b".repeat(300),
            hover: "Some Album".into(),
            art: Some("https://example.invalid/cover.jpg".into()),
            button: Some("Listen".into()),
            start: Some(100),
            end: Some(300),
            kind: 2,
            status: 0,
        }
    }

    #[test]
    fn describes_a_song_within_discords_limits() {
        let activity = activity(&song());
        assert_eq!(activity["type"], 2);
        assert_eq!(activity["details"], "A \u{b7}");
        assert_eq!(activity["state"].as_str().unwrap().len(), 128);
        assert_eq!(activity["timestamps"], json!({"start": 100, "end": 300}));
        assert_eq!(activity["assets"]["large_text"], "Some Album");
        assert_eq!(activity["buttons"][0]["label"], "Listen");
        assert_eq!(
            activity["buttons"][0]["url"],
            "https://music.youtube.com/watch?v=khnokW3Mw24"
        );
        assert!(activity.get("status_display_type").is_none());
        assert_eq!(activity["name"], "Kaiser");
        assert_eq!(activity["details_url"], activity["buttons"][0]["url"]);
        assert_eq!(
            activity["state_url"],
            "https://music.youtube.com/channel/UCartist"
        );
        assert_eq!(
            activity["assets"]["large_url"],
            "https://music.youtube.com/browse/MPREb_album"
        );
    }

    #[test]
    fn adds_the_creators_button_after_the_songs() {
        let mut playing = song();
        playing.support = true;
        playing.links = false;
        let both = activity(&playing);
        assert_eq!(both["buttons"].as_array().unwrap().len(), 2);
        assert_eq!(both["buttons"][1]["url"], CREATOR);
        assert!(both.get("details_url").is_none());
        assert!(both.get("state_url").is_none());
        assert!(both["assets"].get("large_url").is_none());

        playing.button = None;
        let one = activity(&playing);
        assert_eq!(one["buttons"][0]["label"], "Support creator");
    }

    #[tokio::test]
    async fn drops_the_newer_fields_when_discord_refuses_them() {
        let (mut ours, mut discord) = tokio::io::duplex(8192);
        let full = activity(&song());
        let fake = async {
            let (_, first) = receive(&mut discord).await.unwrap();
            assert!(first["args"]["activity"].get("details_url").is_some());
            let no = json!({"evt": "ERROR", "data": {"message": "not allowed"}});
            send(&mut discord, FRAME, &no).await.unwrap();

            let (_, second) = receive(&mut discord).await.unwrap();
            let sent = &second["args"]["activity"];
            assert!(sent.get("details_url").is_none());
            assert!(sent["assets"].get("large_url").is_none());
            assert_eq!(sent["details"], "A \u{b7}");
            send(&mut discord, FRAME, &json!({"evt": null}))
                .await
                .unwrap();
        };
        let (_, shown) = tokio::join!(fake, show(&mut ours, Some(full)));
        assert!(shown.is_ok());
    }

    #[test]
    fn follows_the_choices_made() {
        let mut playing = song();
        playing.details = "  ".into();
        playing.button = Some("x".repeat(40));
        playing.start = None;
        playing.kind = 3;
        playing.status = 2;
        let chosen = activity(&playing);
        assert_eq!(chosen["type"], 3);
        assert_eq!(chosen["status_display_type"], 2);
        assert_eq!(chosen["buttons"][0]["label"].as_str().unwrap().len(), 32);
        assert!(chosen.get("details").is_none());
        assert!(chosen.get("timestamps").is_none());

        // Streaming is not something a program may claim.
        playing.kind = 1;
        playing.button = None;
        let other = activity(&playing);
        assert_eq!(other["type"], 2);
        assert!(other.get("buttons").is_none());
    }

    #[test]
    fn leaves_out_a_cover_discord_could_not_fetch() {
        let mut playing = song();
        playing.art = Some("data:image/png;base64,AAAA".into());
        playing.end = None;
        let activity = activity(&playing);
        assert!(activity.get("assets").is_none());
        assert_eq!(activity["timestamps"], json!({"start": 100}));
    }

    #[tokio::test]
    async fn speaks_the_protocol_and_answers_pings() {
        let (mut ours, mut discord) = tokio::io::duplex(4096);
        let fake = async {
            let (opcode, hello) = receive(&mut discord).await.unwrap();
            assert_eq!((opcode, &hello["client_id"]), (HANDSHAKE, &json!("42")));
            send(&mut discord, FRAME, &json!({"evt": "READY"}))
                .await
                .unwrap();

            let (_, command) = receive(&mut discord).await.unwrap();
            assert_eq!(command["cmd"], "SET_ACTIVITY");
            assert!(command["args"].get("activity").is_none());
            send(&mut discord, PING, &json!({"n": 1})).await.unwrap();
            assert_eq!(receive(&mut discord).await.unwrap().0, PONG);
            send(&mut discord, FRAME, &json!({"evt": null}))
                .await
                .unwrap();
        };
        let us = async {
            handshake(&mut ours, "42").await.unwrap();
            set_activity(&mut ours, None).await.unwrap();
        };
        tokio::join!(fake, us);
    }

    #[tokio::test]
    async fn passes_on_why_discord_refused() {
        let (mut ours, mut discord) = tokio::io::duplex(4096);
        send(
            &mut discord,
            CLOSE,
            &json!({"message": "Invalid Client ID"}),
        )
        .await
        .unwrap();
        let refused = handshake(&mut ours, "1").await.unwrap_err();
        assert_eq!(refused.message(), "Discord said: Invalid Client ID");
    }
}

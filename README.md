# Kaiser

An unofficial YouTube Music player for Windows, Android, iPhone and Linux, written in Rust.

Kaiser works without an account. It talks to YouTube directly, so no other
program is needed to play music. It is not affiliated with or supported by
YouTube or Google, and a change on their side can break any part of it.

## Download

Get the latest build from the [Releases](https://github.com/abdullahk71/Kaiser/releases) page.

| Platform | File | Notes |
|---|---|---|
| Windows 10 and 11 | `Kaiser-<version>-Windows-x64-Setup.exe` | Installer, for your user only |
| Windows, without installing | `Kaiser-<version>-Windows-x64-Portable.exe` | Runs as it is |
| Android 7 and newer | `Kaiser-<version>-Android.apk` | 64-bit phones |
| iPhone, iOS 15 and newer | `Kaiser-<version>-iOS.ipa` | Unsigned, see [Installing on iPhone](#installing-on-iphone) |
| Linux (x86_64) | `Kaiser-<version>-Linux-x86_64.AppImage` or `-Linux-amd64.deb` | Built on Ubuntu 22.04 |

The Windows files are not signed, so Windows may warn before running them: choose
**More info**, then **Run anyway**. The app does not update itself.

## Installing on iPhone

The `.ipa` is unsigned and is not on the App Store, so it is signed as it is
installed (sideloading). Pick the way that fits your phone. **Settings → General
→ About → iOS Version** shows what it runs.

### TrollStore (iOS 15.0 to 16.6.1, 16.7 RC and 17.0 only)

Installs once and does not expire.

1. Install TrollStore with the guide for your version at
   <https://ios.cfw.guide/installing-trollstore/>.
2. Download the `.ipa` on the iPhone, tap **Share**, and choose **TrollStore**.
3. Tap **Install**.

### Sideloadly (iOS 15 and newer, from a Windows PC or Mac)

A free Apple ID is enough. Using a spare one is wise, as you type its password
into a third-party program.

1. Install [Sideloadly](https://sideloadly.io). On Windows it needs iTunes and
   iCloud from Apple's website, not from the Microsoft Store.
2. Connect the iPhone by cable and tap **Trust** on it.
3. Drag the `.ipa` into Sideloadly, enter your Apple ID and press **Start**.
4. On the iPhone, open **Settings → General → VPN & Device Management** and trust
   your Apple ID.
5. On iOS 16 and newer, turn on **Settings → Privacy & Security → Developer
   Mode** and restart when asked.

With a free Apple ID the app stops opening after **7 days**: run Sideloadly again
to renew it. Your library stays. Apple also allows only three such apps at once.

### SideStore (renews on the phone)

[SideStore](https://sidestore.io) needs a computer for its own setup only. After
that, open **My Apps**, tap **+**, pick the `.ipa`, and renew it from the phone
every 7 days.

## Features

- **Search** for songs, artists and albums, with results under the box as you type
- **Home** built from your own listening history, and **Explore** with charts,
  moods and genres
- **Queue** with drag to reorder, radio from any song, and autoplay
- **Now playing** view with time-synced lyrics
- **Equalizer** (10 bands), crossfade, gapless playback and a sleep timer
- **Library**: liked and saved songs, recently played, albums, playlists, and
  pinned songs
- **Offline** downloads, by hand or automatically for the songs you play most
- **Import** playlists from Spotify and YouTube Music
- **Song menu** on right click (press and hold on a phone): like, dislike, hide,
  add to a playlist, save, pin, copy link, download, queue, radio, go to album or
  artist, and song info
- **Background playback** on Android, and close-to-tray on the desktop
- **Discord Rich Presence** on the desktop

Likes, playlists and the rest of the library are kept on your device. They do not
change anything in a YouTube account.

## Platform support

| Platform | State |
|---|---|
| Windows | The main platform, tested by hand |
| Android | Tested in an emulator (Android 9), not yet on a physical phone |
| Linux | Built and started automatically on GitHub, not yet tested by hand |
| iPhone | Built and opened in a simulator on GitHub, not yet on a physical iPhone |

Some things differ between platforms:

- The custom title bar and the choice of output device are Windows only.
- On Android, if the app is swiped away from recent apps, a background service
  carries on with the queue. The equalizer, crossfade and autoplay do not apply
  while it does.
- Some phone makers stop background apps to save battery. Set Kaiser to
  unrestricted in the phone's battery settings if music stops.
- On iPhone, swiping the app away stops the music, and accounts cannot be
  connected. Importing by link or file works.
- On Linux, audio needs the GStreamer "good" and "libav" plugins. The `.deb`
  asks for them and the AppImage carries them.

## Offline downloads

Press the download button on a song, album or playlist. Downloads are listed
under **Library → Offline** and play without a connection.

Songs you have played at least twice are downloaded on their own, 25 by default
(**Settings → Playback**: off, 10, 25, 50 or 100). Downloads made by hand are
never removed automatically. A song is roughly 3 to 4 MB.

Downloading without YouTube Premium is against YouTube's terms. Keep the files
for your own use.

## Importing playlists

Links and files need no sign-in. Use the **Import** page, or the command line.

| Source | What is imported |
|---|---|
| Public Spotify playlist or album link | The first 100 songs |
| Public or unlisted YouTube Music playlist link | The whole playlist |
| Spotify "Download your data" (`Playlist1.json`, `YourLibrary.json`) | Private playlists and liked songs |
| CSV from playlist export tools or Google Takeout | Whatever the file holds |

Spotify songs are matched by title, artist and length. A doubtful match is left
out and listed as not found. Many searches in a row can make YouTube refuse
requests for a while; the import stops and can be continued later.

The Spotify link import reads Spotify's public embed page. It is not an official
API, it can stop working, and Spotify's terms do not allow automated reading. The
file import does not depend on it. File formats and account responses have been
tested on hand-written samples, not on real exports or accounts.

## Connecting accounts (optional)

Sign-in happens in your default browser, and the app never sees your password. On
Windows, tokens are encrypted with DPAPI. On Linux they are plain files that only
your user can read.

### YouTube (Google sign-in)

Uses the official YouTube Data API with read-only access, to copy your liked music
and playlists.

1. Create a project at <https://console.cloud.google.com>.
2. Enable **YouTube Data API v3**.
3. Set up the OAuth consent screen with publishing status "Testing", and add your
   own address under **Test users**.
4. **Create credentials → OAuth client ID → Desktop app**.
5. Paste the client ID and secret into **Settings → YouTube** and press **Sign in**.

A project in "Testing" is signed out after 7 days.

### YouTube Music session (cookies)

There is no official way to show your own home page and private playlists. From
Settings, open music.youtube.com in the browser, then in the developer tools copy
the `Cookie` header of any `youtubei` request and paste it into Kaiser.

This is against YouTube's terms and may get the account restricted, so use a
spare one. These cookies give full access to your Google session: never share
them. They are sent only to music.youtube.com, and audio is still fetched without
the account.

### Spotify

1. Create an app at <https://developer.spotify.com/dashboard> (Web API). Spotify
   currently requires the owner to have Premium.
2. Add `http://127.0.0.1:8898/callback` as a redirect URI.
3. Paste the client ID into **Settings → Spotify** and press **Connect**.

## Discord Rich Presence

Off by default. Turn it on under **Settings → Discord** to show the current song,
artist, cover and time on your profile, with two buttons: **YouTube Music** and
**Support creator**. The text of each line and most parts can be changed there.

It needs the Discord desktop app on the same computer. Anyone who can see your
activity can see what you are listening to.

## Where your data is

| | Folder |
|---|---|
| Windows | `%APPDATA%\dev.kaiser.player\` |
| Linux | `~/.local/share/dev.kaiser.player/` |
| Android and iPhone | The app's private storage |

The library is in `library.json`, imported playlists in `playlists.json` and
downloads in `offline/`. Set `KAISER_DATA_DIR` to use another folder.

## Building from source

A recent stable Rust is needed.

```sh
cargo run -p kaiser-app     # the desktop app
cargo test --workspace
cargo clippy --workspace --all-targets
```

The interface is plain HTML, CSS and JavaScript in `crates/kaiser-app/ui/`, built
into the program. On Windows, quit the app from the tray before building again,
or the build fails with `Access is denied`.

**Linux** also needs the Tauri system libraries. See
[`.github/workflows/linux.yml`](.github/workflows/linux.yml) for the exact list.

**Android** needs JDK 17, the Android SDK and NDK, and the Tauri command line
tool. In `crates/kaiser-app`:

```sh
cargo tauri android build --apk --target aarch64 x86_64
```

The result is unsigned. Sign it with your own key using `apksigner`.

**iPhone** needs a Mac with Xcode. See
[`.github/workflows/ios.yml`](.github/workflows/ios.yml), which builds the
unsigned `.ipa` on GitHub.

## Command line tool

```sh
cargo run -p kaiser-cli -- search songs "daft punk" --pages 2
cargo run -p kaiser-cli -- search artists "daft punk"
cargo run -p kaiser-cli -- search albums "daft punk"
cargo run -p kaiser-cli -- suggest daft
cargo run -p kaiser-cli -- album MPREb_K8qWMWVqXGi
cargo run -p kaiser-cli -- artist UCRr1xG_2WIDs18a6cIiCxeA
cargo run -p kaiser-cli -- playlist PL979721712CED57BB --pages 2
cargo run -p kaiser-cli -- radio khnokW3Mw24
cargo run -p kaiser-cli -- lyrics khnokW3Mw24
cargo run -p kaiser-cli -- url khnokW3Mw24
cargo run -p kaiser-cli -- play khnokW3Mw24      # needs ffplay
cargo run -p kaiser-cli -- import "https://open.spotify.com/playlist/<id>"
```

Add `--json` to any command for the full data.

## How playback works

Kaiser asks YouTube for a visitor ID, then requests the song as YouTube's
visionOS app does. The address that comes back plays directly, without running
player JavaScript or making a token.

- YouTube decides per visitor whether to serve a whole song. Each address is
  checked, and a new visitor is tried if it is cut short.
- Asking for new visitors too often gets a network blocked, so no more than five
  are requested a minute, and one that works is kept for 24 hours.
- **This is the only way songs are fetched.** If YouTube closes it, playback stops
  until another is written.

Time-synced lyrics come from the request the Android app makes. Where there are
none, plain text is shown.

## Project layout

| Path | Contents |
|---|---|
| `crates/kaiser-api/src/request/` | Building and sending requests |
| `crates/kaiser-api/src/parse/` | Reading JSON and HTML, with no network |
| `crates/kaiser-api/src/stream/` | Stream addresses, visitors and cache |
| `crates/kaiser-api/src/client.rs` | The client that joins them |
| `crates/kaiser-api/src/library.rs`, `offline.rs` | The library and downloads |
| `crates/kaiser-api/tests/fixtures/` | Real responses with identifiers removed |
| `crates/kaiser-cli/` | Command line tool |
| `crates/kaiser-app/` | The app (Tauri) |

## When YouTube changes something

For a `could not read the response` error, capture a fresh response and fix the
parser until the tests pass:

```sh
cargo run -p kaiser-cli -- capture songs "daft punk" --out crates/kaiser-api/tests/fixtures/search_songs.json
cargo test
```

Kinds are `songs`, `artists`, `albums`, `album`, `artist`, `playlist`, `player`,
`radio`, `suggestions` and `feed`. If songs do not play while everything else
works, the client identity in `request/device.rs` is probably out of date.

`capture` removes IP addresses, visitor IDs and session tokens, but check the file
before committing it, as YouTube can add new fields. Do not save lyrics, which are
copyrighted.

## Making a release

1. Raise `version` in `Cargo.toml` and `crates/kaiser-app/tauri.conf.json`.
2. Build the Windows files (`cargo tauri build` in `crates/kaiser-app` makes the
   installer and the program in it) and the Android file.
3. Draft a release on GitHub with a new tag such as `v0.2.0`, attach those files
   and publish it. The tag starts the Linux and iPhone builds, which add their
   files to the same release.

Android only installs an update signed with the same key as the app it replaces,
so keep that key and a backup of it.

## Third-party libraries

The API library uses reqwest, serde, serde_json, thiserror, sha1, sha2,
getrandom (MIT or Apache-2.0) and tokio (MIT); the command line tool adds clap
(MIT or Apache-2.0). The app uses Tauri and its single-instance plugin,
tray-icon, windows-sys, windows-core (MIT or Apache-2.0) and webview2-com (MIT).
Their own dependencies are under permissive licenses, apart from five MPL-2.0
crates used unchanged (cssparser, cssparser-macros, selectors, dtoa-short,
option-ext). The iPhone app also names objc2 and objc2-foundation (MIT). The
Android app uses AndroidX and Material Components (Apache-2.0).

## License

Copyright (C) 2026 abdullahk71.

Kaiser is free software under the [GNU General Public License, version 3](LICENSE).
You may use, change and share it; a version you pass on must come with its source
under the same license. It comes with no warranty.

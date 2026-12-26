mod output;
mod play;

use std::error::Error;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use kaiser_api::model::Card;
use kaiser_api::request::{Transport, search::Filter};
use kaiser_api::{Client, fixture, parse};
use serde_json::Value;

/// Try out the kaiser-api library.
#[derive(Parser)]
#[command(version)]
struct Cli {
    /// Print results as JSON.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Search YouTube Music.
    Search {
        kind: Kind,
        query: String,
        /// How many result pages to fetch (about 20 results each).
        #[arg(long, default_value_t = 1)]
        pages: u32,
    },
    /// Get a temporary audio URL for a song.
    Url { video_id: String },
    /// Show an album (`MPREb_…`).
    Album { id: String },
    /// Show an artist (`UC…`).
    Artist { id: String },
    /// Show a playlist.
    Playlist {
        id: String,
        /// How many pages of tracks to fetch (100 tracks each).
        #[arg(long, default_value_t = 1)]
        pages: u32,
    },
    /// Play a song with ffplay. Press Ctrl+C to stop.
    Play { video_id: String },
    /// Songs that would play after this one.
    Radio {
        video_id: String,
        #[arg(long, default_value_t = 1)]
        pages: u32,
    },
    /// Show a song's lyrics.
    Lyrics { video_id: String },
    /// Complete a partly typed search.
    Suggest { input: String },
    /// Find the songs of a Spotify or YouTube playlist link, or an exported
    /// CSV or JSON file.
    Import {
        source: String,
        /// Only look up this many songs of each playlist.
        #[arg(long)]
        limit: Option<usize>,
    },
    /// Save a raw response, without identifiers, for use as a test fixture.
    Capture {
        kind: CaptureKind,
        /// Search text, or an id.
        query: String,
        #[arg(long)]
        out: PathBuf,
        /// Capture the second page instead of the first.
        #[arg(long)]
        next_page: bool,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Kind {
    Songs,
    Artists,
    Albums,
}

#[derive(Clone, Copy, ValueEnum)]
enum CaptureKind {
    Songs,
    Artists,
    Albums,
    Album,
    Artist,
    Playlist,
    Player,
    Radio,
    Suggestions,
    /// A browsing page, by id such as `FEmusic_home`.
    Feed,
}

impl From<Kind> for Filter {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::Songs => Self::Songs,
            Kind::Artists => Self::Artists,
            Kind::Albums => Self::Albums,
        }
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    match run(Cli::parse()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli) -> Result<(), Box<dyn Error>> {
    let client = Client::new()?;
    match cli.command {
        Command::Search { kind, query, pages } => {
            search(&client, kind, &query, pages, cli.json).await?;
        }
        Command::Url { video_id } => {
            let stream = client.stream(&video_id).await?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&stream)?);
            } else {
                output::stream(&stream);
            }
        }
        Command::Album { id } => {
            let album = client.album(&id).await?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&album)?);
            } else {
                output::album(&album);
            }
        }
        Command::Artist { id } => {
            let artist = client.artist(&id).await?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&artist)?);
            } else {
                output::artist(&artist);
            }
        }
        Command::Playlist { id, pages } => {
            let mut playlist = client.playlist(&id).await?;
            for _ in 1..pages {
                let Some(token) = playlist.tracks.continuation.take() else {
                    break;
                };
                let next = client.more_playlist_tracks(&token).await?;
                playlist.tracks.items.extend(next.items);
                playlist.tracks.continuation = next.continuation;
            }
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&playlist)?);
            } else {
                output::playlist(&playlist);
            }
        }
        Command::Play { video_id } => {
            let stream = client.stream(&video_id).await?;
            play::play(&stream).await?;
        }
        Command::Radio { video_id, pages } => {
            let mut page = client.radio(&video_id).await?;
            for _ in 1..pages {
                let Some(token) = page.continuation.take() else {
                    break;
                };
                let next = client.more_radio(&token).await?;
                for song in next.items {
                    if !page.items.iter().any(|s| s.video_id == song.video_id) {
                        page.items.push(song);
                    }
                }
                page.continuation = next.continuation;
            }
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&page)?);
            } else {
                output::songs(&page.items);
            }
        }
        Command::Lyrics { video_id } => {
            let lyrics = client.lyrics(&video_id).await?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&lyrics)?);
            } else if let Some(lyrics) = lyrics {
                println!("{}", lyrics.text);
                if let Some(source) = lyrics.source {
                    println!("\n{source}");
                }
            } else {
                println!("no lyrics");
            }
        }
        Command::Suggest { input } => {
            let suggestions = client.suggestions(&input).await?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&suggestions)?);
            } else {
                suggestions.queries.iter().for_each(|s| println!("{s}"));
                for result in &suggestions.results {
                    match result {
                        Card::Song(song) => println!("song    {}  {}", song.video_id, song.title),
                        Card::Artist(artist) => println!("artist  {}  {}", artist.id, artist.name),
                        _ => {}
                    }
                }
            }
        }
        Command::Import { source, limit } => import(&client, &source, limit, cli.json).await?,
        Command::Capture {
            kind,
            query,
            out,
            next_page,
        } => {
            let mut response = capture(client.transport(), kind, &query, next_page).await?;
            fixture::scrub(&mut response);
            std::fs::write(&out, serde_json::to_string_pretty(&response)?)?;
            println!("saved {}", out.display());
        }
    }
    Ok(())
}

async fn import(
    client: &Client,
    source: &str,
    limit: Option<usize>,
    json: bool,
) -> Result<(), Box<dyn Error>> {
    let path = std::path::Path::new(source);
    let lists = if path.is_file() {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        client.import_file(&name, &std::fs::read_to_string(path)?)?
    } else {
        vec![client.import_link(source).await?]
    };
    for list in lists {
        let wanted = limit.unwrap_or(list.tracks.len()).min(list.tracks.len());
        eprintln!("{}: looking up {wanted} songs", list.name);
        let mut found = Vec::new();
        let mut stopped = None;
        for track in &list.tracks[..wanted] {
            match client.find_song(track).await {
                Ok(Some(song)) => found.push(song),
                Ok(None) => eprintln!(
                    "  not found: {} - {}",
                    track.title,
                    track.artists.join(", ")
                ),
                // Still print what was found before giving up.
                Err(error) => {
                    stopped = Some(error);
                    break;
                }
            }
        }
        if json {
            println!("{}", serde_json::to_string_pretty(&found)?);
        } else {
            output::songs(&found);
        }
        eprintln!("{}: found {} of {wanted}", list.name, found.len());
        if let Some(error) = stopped {
            return Err(error.into());
        }
        if list.truncated {
            eprintln!(
                "note: the link only shows the first {} songs; use a file export for the rest",
                list.tracks.len()
            );
        }
    }
    Ok(())
}

/// Fetch up to `$pages` pages, then print them all.
macro_rules! paged {
    ($first:expr, $client:ident . $more:ident, $pages:expr, $json:expr, $print:path) => {{
        let mut page = $first.await?;
        for _ in 1..$pages {
            let Some(token) = page.continuation.take() else {
                break;
            };
            let next = $client.$more(&token).await?;
            page.items.extend(next.items);
            page.continuation = next.continuation;
        }
        if $json {
            println!("{}", serde_json::to_string_pretty(&page)?);
        } else {
            $print(&page.items);
        }
    }};
}

async fn search(
    client: &Client,
    kind: Kind,
    query: &str,
    pages: u32,
    json: bool,
) -> Result<(), Box<dyn Error>> {
    match kind {
        Kind::Songs => paged!(
            client.search_songs(query),
            client.more_songs,
            pages,
            json,
            output::songs
        ),
        Kind::Artists => paged!(
            client.search_artists(query),
            client.more_artists,
            pages,
            json,
            output::artists
        ),
        Kind::Albums => paged!(
            client.search_albums(query),
            client.more_albums,
            pages,
            json,
            output::albums
        ),
    }
    Ok(())
}

async fn capture(
    transport: &Transport,
    kind: CaptureKind,
    query: &str,
    next_page: bool,
) -> Result<Value, Box<dyn Error>> {
    let filter = match kind {
        CaptureKind::Songs => Some(Filter::Songs),
        CaptureKind::Artists => Some(Filter::Artists),
        CaptureKind::Albums => Some(Filter::Albums),
        CaptureKind::Album
        | CaptureKind::Artist
        | CaptureKind::Playlist
        | CaptureKind::Player
        | CaptureKind::Radio
        | CaptureKind::Suggestions
        | CaptureKind::Feed => None,
    };
    let first = match (filter, kind) {
        (Some(filter), _) => transport.search(query, filter).await?,
        (None, CaptureKind::Playlist) => transport.browse(&format!("VL{query}")).await?,
        (None, CaptureKind::Player) => transport.player(query).await?,
        (None, CaptureKind::Radio) => transport.next(query).await?,
        (None, CaptureKind::Suggestions) => transport.search_suggestions(query).await?,
        // `id:params` for pages that take parameters.
        (None, CaptureKind::Feed) if query.contains(':') => {
            let (id, params) = query.split_once(':').expect("just checked");
            transport.browse_with(id, params).await?
        }
        (None, _) => transport.browse(query).await?,
    };
    if !next_page {
        return Ok(first);
    }
    let token = match kind {
        CaptureKind::Songs => parse::search::songs(&first)?.continuation,
        CaptureKind::Artists => parse::search::artists(&first)?.continuation,
        CaptureKind::Albums => parse::search::albums(&first)?.continuation,
        CaptureKind::Playlist => parse::playlist::details(&first, query)?.tracks.continuation,
        CaptureKind::Radio => parse::radio::queue(&first)?.continuation,
        CaptureKind::Album
        | CaptureKind::Artist
        | CaptureKind::Player
        | CaptureKind::Suggestions => None,
        CaptureKind::Feed => parse::feed::feed(&first)?.continuation,
    }
    .ok_or("there is no second page")?;
    Ok(match (filter, kind) {
        (Some(_), _) => transport.search_continuation(&token).await?,
        (None, CaptureKind::Radio) => transport.next_continuation(&token).await?,
        (None, CaptureKind::Feed) => transport.feed_continuation(&token).await?,
        (None, _) => transport.browse_continuation(&token).await?,
    })
}

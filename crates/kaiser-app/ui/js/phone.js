// On Android the app is told what is playing, so that music carries on with the
// screen off and the phone's own controls work. It is also told the queue, to
// play on from once this page is swiped away. Elsewhere this does nothing.
import { art, names } from "./dom.js";
import * as playback from "./player.js";
import { prefs } from "./prefs.js";

const phone = window.KaiserPhone;
const { player } = playback;
const audio = player.audio;

const BEFORE = 20; // songs behind the current one that are passed on
const MOST = 120;

let sent = ""; // which queue the app has

function tellQueue() {
  const songs = player.queue
    .slice(Math.max(0, player.index - BEFORE))
    .filter((song) => song.available || song === player.song)
    .slice(0, MOST);
  const index = songs.indexOf(player.song);
  const key = [index, player.repeat, ...songs.map((song) => song.video_id)].join();
  if (key === sent) return;
  sent = key;
  phone.queue(JSON.stringify({
    index,
    repeat: player.repeat,
    songs: songs.map((song) => ({
      song,
      title: song.title,
      artist: names(song.artists),
      art: art(song.thumbnails, 256) ?? "",
    })),
  }));
}

function tell() {
  const song = player.song;
  if (!song) return phone.stopped();
  tellQueue();
  phone.playing(
    song.title,
    names(song.artists),
    art(song.thumbnails, 256),
    player.playing,
    player.playing && !player.loading && audio.readyState >= 3,
    player.position || 0,
    audio.duration || song.duration_seconds || 0,
  );
}

// What the buttons in the notification, on the lock screen and on headphones do.
const actions = {
  play: () => player.playing || playback.toggle(),
  pause: () => player.playing && playback.toggle(),
  next: playback.next,
  previous: playback.previous,
  seek: playback.seek,
};

// If music went on after the page was last closed, takes it over from there.
export function takeBack() {
  const carried = phone?.takeBack();
  if (!carried) return;
  const { queue, index, position, playing } = JSON.parse(carried);
  if (playing || prefs.resume) playback.resume(queue, index, position, playing);
}

if (phone) {
  window.kaiserPhone = (action, at) => actions[action]?.(at);
  player.onChange(tell);
  for (const event of ["play", "playing", "pause", "waiting", "seeked", "durationchange"]) {
    audio.addEventListener(event, tell);
  }
}

// How the listener wants things to behave. Kept in localStorage.

const saved = JSON.parse(localStorage.getItem("prefs") ?? "{}");

export const prefs = {
  autoplay: true, // go on with similar songs when the queue runs out
  preload: true, // look streams up before they are asked for
  follow: true, // lyrics scroll with the song
  lyricsSize: "medium", // small | medium | large
  crossfade: 0, // seconds one song fades into the next; 0 is gapless
  resume: true, // open with the queue of last time
  tray: true, // keep playing when the window is closed
  chartsCountry: "", // two letters, or empty for YouTube's choice
  videos: false, // let music videos, and their thumbnails, be recommended
  keepOffline: 25, // how many of the most played songs to download; 0 is none
  ...saved,
};

export function setPref(name, value) {
  prefs[name] = value;
  saved[name] = value;
  localStorage.setItem("prefs", JSON.stringify(saved));
  apply();
}

// The ones the stylesheet reads.
function apply() {
  document.body.dataset.lyrics = prefs.lyricsSize;
}
apply();

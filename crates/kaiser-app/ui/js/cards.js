// Rows, cards and shelves shared by the views.
import { art, clock, el, icon, iconButton, join, names, picture, setIcon, toast } from "./dom.js";
import { library } from "./library.js";
import { offline } from "./offline.js";
import { addNext, play, radio } from "./player.js";
import { go } from "./router.js";

// A span, not a button: a button cannot be cut off with "…" part way through.
export function textLink(text, action) {
  const run = (event) => {
    event.stopPropagation();
    action();
  };
  return el("span", {
    className: "link",
    textContent: text,
    role: "link",
    tabIndex: 0,
    onclick: run,
    onkeydown: (event) => event.key === "Enter" && run(event),
  });
}

export function artistLinks(artists) {
  return artists.flatMap((artist, i) => [
    i ? ", " : "",
    artist.id ? textLink(artist.name, () => go({ name: "artist", id: artist.id })) : artist.name,
  ]);
}

export function likeButton(song) {
  const node = iconButton("heart", "Like", () => library.toggleLike(song), "like");
  node.dataset.like = song.video_id;
  node.classList.toggle("on", library.isLiked(song.video_id));
  return node;
}

// Shows whether a song is on the device; pressing it fetches or removes it.
export function markDownload(node) {
  const id = node.dataset.download;
  const here = offline.has(id);
  node.classList.toggle("on", here);
  node.classList.toggle("busy", offline.pending(id));
  if (node.dataset.shown !== String(here)) {
    node.dataset.shown = here;
    setIcon(node, here ? "downloaded" : "download");
    node.title = node.ariaLabel = here ? "Remove download" : "Download";
  }
}

export function toggleDownload(song) {
  if (offline.has(song.video_id)) offline.remove(song.video_id);
  else offline.download([song]);
}

function downloadButton(song) {
  const node = iconButton("download", "Download", () => toggleDownload(song), "hover download");
  node.dataset.download = song.video_id;
  markDownload(node);
  return node;
}

function clickable(node, action) {
  node.tabIndex = 0;
  node.onclick = action;
  // Only for the node itself: Enter on a button inside is that button's.
  node.onkeydown = (event) => {
    if (event.key === "Enter" && event.target === node) action();
  };
  return node;
}

// One line of a song list. `number` replaces the picture on album pages.
export function songRow(song, action, { number, actions = true } = {}) {
  const sub = el("div", { className: "sub" }, artistLinks(song.artists));
  if (song.album && !number) {
    sub.append(" • ", textLink(song.album.name, () => go({ name: "album", id: song.album.id })));
  }
  const node = el("div", { className: `row${song.available ? "" : " unavailable"}` },
    number ? el("span", { className: "number", textContent: number }) : picture(song.thumbnails, 44),
    el("div", { className: "text" },
      el("div", { className: "title" }, song.title, song.explicit && el("span", { className: "badge", textContent: "E" })),
      sub),
    el("span", { className: "plays", textContent: song.plays ?? "" }),
    actions && song.available && el("div", { className: "actions" },
      iconButton("playNext", "Play next", () => addNext(song), "hover"),
      iconButton("radio", "Start radio", () => radio(song), "hover"),
      downloadButton(song),
      likeButton(song)),
    el("span", { className: "time", textContent: clock(song.duration_seconds) }));
  node.dataset.video = song.video_id;
  node.song = song; // for the right-click menu
  return song.available ? clickable(node, action) : node;
}

// Rows where playing one carries on down the same list.
export function songList(songs, options = {}) {
  return el("div", { className: "list" }, songs.map((song, i) =>
    songRow(song, () => play(songs, i), { ...options, number: options.numbered ? String(i + 1) : undefined })));
}

export function artistRow(artist) {
  return clickable(el("div", { className: "row" },
    picture(artist.thumbnails, 44, "round"),
    el("div", { className: "text" },
      el("div", { className: "title", textContent: artist.name }),
      el("div", { className: "sub", textContent: artist.audience ?? "" }))),
  () => go({ name: "artist", id: artist.id }));
}

const isWide = (thumbnails) => thumbnails.some((t) => t.width > t.height * 1.2);

function tile({ thumbnails, title, sub, round, video, playable, action }) {
  return clickable(el("div", { className: `card${round ? " round" : ""}${video ? " video" : ""}` },
    el("div", { className: "art" },
      picture(thumbnails, video ? 300 : 176),
      playable && el("span", { className: "overlay" }, icon("play"))),
    el("div", { className: "title", textContent: title }),
    el("div", { className: "sub", textContent: sub ?? "" })), action);
}

// Any entry of a browsing page.
export function card(item) {
  switch (item.type) {
    case "song": {
      const node = tile({
        thumbnails: item.thumbnails,
        title: item.title,
        sub: join(names(item.artists), item.plays),
        video: isWide(item.thumbnails),
        playable: true,
        action: () => radio(item),
      });
      node.dataset.video = item.video_id;
      node.song = item;
      return node;
    }
    case "album":
      return tile({
        thumbnails: item.thumbnails,
        title: item.title,
        sub: join(item.kind, names(item.artists), item.year),
        action: () => go({ name: "album", id: item.id }),
      });
    case "playlist":
      return tile({
        thumbnails: item.thumbnails,
        title: item.title,
        sub: item.subtitle,
        action: () => go({ name: "playlist", id: item.id }),
      });
    case "local":
      return tile({
        thumbnails: item.songs[0]?.thumbnails ?? [],
        title: item.name,
        sub: `${item.songs.length} songs`,
        action: () => go({ name: "local", id: item.id }),
      });
    case "artist":
      return tile({
        thumbnails: item.thumbnails,
        title: item.name,
        sub: item.audience,
        round: true,
        action: () => go({ name: "artist", id: item.id }),
      });
    case "category": {
      const node = el("button", {
        type: "button",
        className: "mood",
        textContent: item.title,
        onclick: () => go({ name: "category", params: item.params, title: item.title }),
      });
      if (item.color !== null) node.style.setProperty("--mood", `#${(item.color & 0xffffff).toString(16).padStart(6, "0")}`);
      return node;
    }
    default:
      return null;
  }
}

export const typed = (type, items) => items.map((item) => ({ type, ...item }));

// What "not interested" keeps about an entry.
function hiddenFrom(item) {
  switch (item.type) {
    case "song": return { kind: "song", id: item.video_id, name: `${item.title} — ${names(item.artists)}` };
    case "artist": return { kind: "artist", id: item.id, name: item.name };
    case "album":
    case "playlist": return { kind: item.type, id: item.id, name: item.title };
    default: return null;
  }
}

// A card that can be waved away.
function dismissable(item) {
  const node = card(item);
  const hidden = hiddenFrom(item);
  if (!node || !hidden) return node;
  node.querySelector(".art").append(iconButton("close", "Not interested", () => {
    node.remove();
    library.toggleHidden(hidden);
    toast("Hidden. Settings, under Suggestions, can bring it back.");
  }, "dismiss"));
  return node;
}

// A titled row that scrolls sideways.
export function shelf(title, items, more, { dismiss = false } = {}) {
  if (!items.length) return null;
  const track = el("div", { className: "shelf" }, items.map(dismiss ? dismissable : card));
  const scroll = (direction) => track.scrollBy({ left: direction * track.clientWidth * 0.85, behavior: "smooth" });
  return el("section", {},
    el("div", { className: "heading" },
      el("h2", { textContent: title }),
      more && textLink("See all", more),
      el("div", { className: "arrows" },
        iconButton("back", "Scroll left", () => scroll(-1)),
        iconButton("back", "Scroll right", () => scroll(1), "flip"))),
    track);
}

export const section = (title, ...content) =>
  el("section", {}, el("div", { className: "heading" }, el("h2", { textContent: title })), ...content);

// Small tiles for jumping back to something recent.
export function quickPicks(songs) {
  return el("div", { className: "picks" }, songs.map((song) => {
    const node = clickable(el("div", { className: "pick" },
      el("img", { src: art(song.thumbnails, 52), alt: "", loading: "lazy" }),
      el("div", { className: "text" },
        el("div", { className: "title", textContent: song.title }),
        el("div", { className: "sub", textContent: names(song.artists) }))),
    () => radio(song));
    node.dataset.video = song.video_id;
    node.song = song;
    return node;
  }));
}

// One function per page. Each fills `page` and may return a function that
// refreshes the parts that come from the local library.
import { accounts } from "./accounts.js";
import { api } from "./api.js";
import { artistLinks, artistRow, card, quickPicks, section, shelf, songList, songRow, textLink, typed } from "./cards.js";
import { $, bone, button, el, icon, join, names, picture, skeleton, toast } from "./dom.js";
import { forYou, seeds } from "./foryou.js";
import { library } from "./library.js";
import { offline } from "./offline.js";
import { play, player, radio, toggle } from "./player.js";
import { prefs, setPref } from "./prefs.js";
import { back, fail, go } from "./router.js";
import { importView } from "./importer.js";

const title = (text) => el("h1", { textContent: text });
const empty = (text) => el("p", { className: "empty", textContent: text });

// A button that fetches the next page and appends it. `dataset.auto` marks a
// press nobody made, whose failure is not worth a message.
function loadMore(token, fetch, append, label = "Show more") {
  if (!token) return null;
  const node = button(label, async () => {
    const auto = node.dataset.auto;
    delete node.dataset.auto;
    node.disabled = true;
    try {
      const page = await fetch(token);
      node.remove();
      append(page);
    } catch (error) {
      node.disabled = false;
      if (!auto) fail(error);
    }
  }, { className: "more" });
  return node;
}

// Sections of a browsing page; grids of moods are not scrolled sideways.
function feedSection({ title: heading, items }, options) {
  if (items[0]?.type === "category") {
    return section(heading, el("div", { className: "moods" }, items.map(card)));
  }
  return shelf(heading, items.filter((item) => library.recommends(item)), null, options);
}

function fill(page, feed, options) {
  page.append(...feed.sections.map((part) => feedSection(part, options)).filter(Boolean));
  const more = loadMore(feed.continuation, api.moreFeed, (next) => fill(page, next, options));
  if (!more) return;
  page.append(more);
  const watcher = new IntersectionObserver(([entry]) => {
    if (!entry.isIntersecting) return;
    watcher.disconnect();
    more.dataset.auto = "1";
    more.click();
  }, { root: $("content"), rootMargin: "400px" });
  watcher.observe(more);
}

// The big card at the top: what was playing, or where to begin.
function headline() {
  const song = library.recent[0];
  if (!song) {
    return el("div", { className: "headline" },
      el("p", { className: "label", textContent: "Welcome to Kaiser" }),
      el("h2", { textContent: "Find something to play" }),
      el("div", { className: "buttons-row" },
        button("Explore", () => go({ name: "explore" }), { iconName: "compass", className: "onaccent" }),
        button("Import playlists", () => go({ name: "import" }), { iconName: "import", className: "onaccent" })));
  }
  const node = el("div", { className: "headline" },
    picture(song.thumbnails, 220, "disc"),
    el("p", { className: "label", textContent: "Continue listening" }),
    el("h2", { textContent: song.title }),
    el("p", { className: "by", textContent: names(song.artists) }),
    el("div", { className: "buttons-row" },
      // Where it was left off, if that is what waits in the player.
      button("Play", () => {
        if (player.song?.video_id !== song.video_id) radio(song);
        else if (!player.playing) toggle();
      }, { iconName: "play", className: "onaccent" })));
  node.song = song; // for the right-click menu
  return node;
}

// Pinned songs first, then what was played before the one in the headline.
function listenAgain() {
  const rest = library.recent.slice(1).filter((song) =>
    !library.isPinned(song.video_id) && !library.isHidden({ type: "song", ...song }));
  return [...library.pinned, ...rest].slice(0, Math.max(8, library.pinned.length));
}

async function home(_, page) {
  const local = el("div");
  const rest = el("div");
  let built = null; // the songs `rest` was last built from
  // A connected YouTube Music session has a home page of its own.
  const picks = () => (accounts.youtube.name ? [] : seeds());
  const key = (songs) =>
    `${songs.map((song) => song.video_id).join()}/${library.hidden.length}/${prefs.videos}`;

  async function discover() {
    const songs = picks();
    const wanted = (built = key(songs));
    const mine = songs.length ? await forYou(songs) : [];
    // With nothing to go on, YouTube's page for your country is what there is.
    const feed = mine.length ? null : await api.home();
    if (wanted !== built) return; // overtaken by a newer build
    rest.replaceChildren(...mine);
    if (feed) return fill(rest, feed, { dismiss: true });
    rest.append(loadMore("home", () => api.home(), (more) => fill(rest, more, { dismiss: true }),
      "Show what is popular in your region"));
  }

  // `opened` is set when you come to the page, not when it changes under you:
  // shelves must not move while you are picking from them.
  const refresh = (opened) => {
    const again = listenAgain();
    local.replaceChildren(...[
      headline(),
      again.length && section("Listen again", quickPicks(again)),
      shelf("Songs you like", typed("song", library.liked.slice(0, 20)), () => go({ name: "library" })),
    ].filter(Boolean));
    if (opened && key(picks()) !== built) discover().catch(fail);
  };
  // Your own things first; they need no network.
  page.append(local, rest);
  refresh();
  await discover();
  return refresh;
}

function chartSection(part) {
  if (part.items[0]?.type !== "artist") return feedSection(part);
  const artists = part.items.filter((artist) => !library.isHidden(artist));
  const list = el("div", { className: "list ranked" });
  const rank = (artist, i) => el("div", { className: "rank" }, el("span", { textContent: i + 1 }), artistRow(artist));
  list.append(...artists.slice(0, 10).map(rank));
  const all = artists.length > 10 && button(`Show all ${artists.length}`, (node) => {
    list.append(...artists.slice(10).map((a, i) => rank(a, i + 10)));
    node.remove();
  }, { className: "more" });
  return section(part.title, list, all);
}

// The charts of one country at a time, chosen above them.
function chartsFor(first) {
  const region = new Intl.DisplayNames(["en"], { type: "region" });
  const label = (code) => (code === "ZZ" ? "Global" : region.of(code));
  const codes = [...first.countries].sort((a, b) =>
    (b === "ZZ") - (a === "ZZ") || label(a).localeCompare(label(b)));
  const select = el("select", { className: "field", ariaLabel: "Charts country" },
    codes.map((code) => el("option", { value: code, textContent: label(code) })));
  const body = el("div");
  const show = (charts) => body.replaceChildren(...charts.sections.map(chartSection).filter(Boolean));
  select.value = first.selected ?? "ZZ";
  select.onchange = async () => {
    const wanted = select.value;
    setPref("chartsCountry", wanted);
    body.replaceChildren(skeleton(bone("sk-line"), bone("sk-line short")));
    try {
      const charts = await api.charts(wanted);
      if (select.value === wanted) show(charts);
    } catch (error) {
      if (select.value === wanted) body.replaceChildren(empty(String(error)));
    }
  };
  show(first);
  return [el("div", { className: "heading charts-for" }, el("h2", { textContent: "Charts for" }), select), body];
}

async function explore(_, page) {
  // Charts are extra: the page still works without them.
  const [feed, charts] = await Promise.all([
    api.explore(),
    api.charts(prefs.chartsCountry || null).catch(() => null),
  ]);
  page.append(title("Explore"));
  const videos = feed.sections.filter((s) => s.items[0]?.type !== "category");
  const moods = feed.sections.filter((s) => s.items[0]?.type === "category");
  const parts = (list) => list.map((part) => feedSection(part)).filter(Boolean);
  page.append(...parts(videos));
  if (charts) page.append(...chartsFor(charts));
  page.append(...parts(moods));
}

async function category(route, page) {
  const feed = await api.category(route.params);
  page.append(title(route.title));
  fill(page, feed);
}

const SEARCH_TABS = [["all", "All"], ["songs", "Songs"], ["artists", "Artists"], ["albums", "Albums"]];

async function search(route, page) {
  const { query, kind } = route;
  if (!query) {
    page.append(title("Search"), empty("Type a song, artist or album in the box above."));
    return;
  }
  page.append(el("div", { className: "chips" }, SEARCH_TABS.map(([id, label]) =>
    el("button", {
      type: "button",
      className: `chip${id === kind ? " active" : ""}`,
      textContent: label,
      onclick: () => id !== kind && go({ name: "search", query, kind: id }, { replace: true }),
    }))));

  if (kind === "all") {
    const [songs, artists, albums] = await Promise.all(["songs", "artists", "albums"].map((k) => api.search(k, query)));
    const tab = (k) => () => go({ name: "search", query, kind: k }, { replace: true });
    const top = songs.items.slice(0, 5);
    page.append(...[
      top.length && el("section", {},
        el("div", { className: "heading" }, el("h2", { textContent: "Songs" }), textLink("See all", tab("songs"))),
        // A song picked from search starts its radio, like the website does.
        el("div", { className: "list" }, top.map((song) => songRow(song, () => radio(song))))),
      shelf("Artists", typed("artist", artists.items), tab("artists")),
      shelf("Albums", typed("album", albums.items), tab("albums")),
    ].filter(Boolean));
    return;
  }

  const first = await api.search(kind, query);
  const container = el("div", { className: kind === "albums" ? "grid" : "list" });
  const render = {
    songs: (song) => songRow(song, () => radio(song)),
    artists: artistRow,
    albums: (album) => card({ type: "album", ...album }),
  }[kind];
  const add = (next) => {
    container.append(...next.items.map(render));
    const more = loadMore(next.continuation, (token) => api.more(kind, token), add);
    if (more) page.append(more);
  };
  page.append(container);
  add(first);
  if (!first.items.length) page.append(empty("Nothing found."));
}

const LIBRARY_TABS = [["liked", "Liked"], ["recent", "Recently played"], ["saved", "Saved"],
  ["offline", "Offline"],
  ["albums", "Albums"], ["playlists", "Playlists"]];

// Downloads songs, saying so, as nothing else on the page would show it.
function downloadAll(songs) {
  const fresh = songs.filter((song) => song.available && !offline.has(song.video_id));
  offline.download(songs);
  toast(fresh.length ? `Downloading ${fresh.length} ${fresh.length === 1 ? "song" : "songs"}` : "Already downloaded");
}

const downloadButtonFor = (songs) =>
  button("Download", async () => downloadAll(await songs()), { iconName: "download" });

// What is on the device, with the room it takes.
function offlineTab() {
  const songs = offline.songs;
  const fetching = offline.waiting && `downloading ${offline.waiting} more`;
  if (!songs.length) {
    return [empty(fetching ? `${offline.waiting} on the way.`
      : "Press the download button on a song, album or playlist. The songs you play most are downloaded on their own.")];
  }
  let sure = false;
  const clear = button("Remove all", (node) => {
    if (sure) return offline.clear();
    sure = true;
    node.querySelector("span").textContent = "Click again to remove";
  });
  const size = offline.bytes / 1048576;
  return [
    el("p", { className: "meta", textContent: join(`${songs.length} ${songs.length === 1 ? "song" : "songs"}`,
      size < 1024 ? `${Math.ceil(size)} MB` : `${(size / 1024).toFixed(1)} GB`, fetching) }),
    playButtons(songs, clear),
    songList(songs),
  ];
}

async function libraryView(route, page) {
  let tab = route.tab ?? "liked";
  let theirs = null; // the account's playlists, once asked for
  const chips = el("div", { className: "chips" });
  const body = el("div");

  // Playlists of the connected YouTube account, liked songs first.
  function account() {
    theirs ??= api.youtubePlaylists().then((found) => {
      const liked = found.find((p) => p.id === "LM")
        ?? { id: "LM", title: "Liked Music", subtitle: "Playlist", thumbnails: [] };
      return [liked, ...found.filter((p) => p !== liked)];
    });
    body.replaceChildren(skeleton(bone("sk-line"), bone("sk-line short")));
    theirs.then(
      (found) => tab === "youtube" && body.replaceChildren(el("div", { className: "grid" }, typed("playlist", found).map(card))),
      (error) => {
        theirs = null;
        if (tab === "youtube") body.replaceChildren(empty(String(error)));
      });
  }

  const refresh = (_, changed) => {
    // A long list is not built again for a change it does not show.
    if (changed && !changed.includes(tab) && !(tab === "playlists" && changed.includes("local"))) return;
    const tabs = accounts.youtube.name ? [...LIBRARY_TABS, ["youtube", "YouTube Music"]] : LIBRARY_TABS;
    chips.replaceChildren(...tabs.map(([id, label]) => el("button", {
      type: "button",
      className: `chip${id === tab ? " active" : ""}`,
      textContent: label,
      onclick: () => {
        tab = id;
        refresh();
      },
    })));
    if (tab === "youtube") return account();
    if (tab === "offline") return body.replaceChildren(...offlineTab());
    // Imported playlists sit in front of the saved ones.
    const local = tab === "playlists" ? typed("local", library.local) : [];
    const items = library[tab];
    const nothing = {
      liked: "Tap the heart on a song to keep it here.",
      recent: "Songs you play show up here.",
      saved: "Right-click a song and choose “Save to library” to keep it here.",
      albums: "Save an album from its page to keep it here.",
      playlists: "Save a playlist from its page, or bring one in with Import.",
    }[tab];
    if (!items.length && !local.length) return body.replaceChildren(empty(nothing));
    if (tab === "albums" || tab === "playlists") {
      const type = tab === "albums" ? "album" : "playlist";
      return body.replaceChildren(el("div", { className: "grid" }, [...local, ...typed(type, items)].map(card)));
    }
    // A snapshot: playing adds to "recent" and must not reorder the queue.
    const songs = [...items];
    body.replaceChildren(playButtons(songs), songList(songs));
  };
  page.append(title("Library"), chips, body);
  refresh();
  return refresh;
}

function playButtons(songs, ...extra) {
  return el("div", { className: "buttons-row" },
    button("Play", () => play(songs, 0, { shuffle: false }), { iconName: "play", className: "primary" }),
    button("Shuffle", () => play(songs, 0, { shuffle: true }), { iconName: "shuffle" }),
    ...extra);
}

function saveButton(isSaved, toggle) {
  const node = button("", () => toggle().then(update), { iconName: "save" });
  const update = () => {
    const saved = isSaved();
    node.classList.toggle("on", saved);
    node.querySelector("span").textContent = saved ? "Saved" : "Save";
  };
  update();
  return node;
}

// A playlist kept on this device, such as an import.
async function localPlaylist(route, page) {
  const playlist = library.local.find((p) => p.id === route.id);
  if (!playlist) {
    page.append(empty("This playlist was removed."));
    return;
  }
  const { songs } = playlist;
  const fetch = downloadButtonFor(() => songs);
  let sure = false;
  const remove = button("Remove", async (node) => {
    if (!sure) {
      sure = true;
      node.querySelector("span").textContent = "Click again to remove";
      return;
    }
    await library.removeLocal(playlist.id);
    back();
  });
  page.append(
    hero({
      thumbnails: songs[0]?.thumbnails ?? [],
      heading: playlist.name,
      lines: [`${songs.length} songs • on this device`],
      actions: playButtons(songs, fetch, remove),
    }),
    songList(songs));
}

function hero({ thumbnails, heading, lines, description, round, actions }) {
  const about = description && el("p", { className: "description", textContent: description, title: "Show more" });
  if (about) about.onclick = () => about.classList.toggle("open");
  return el("div", { className: "hero" },
    picture(thumbnails, 200, round ? "round" : ""),
    el("div", {},
      el("h1", { textContent: heading }),
      ...lines.filter(Boolean).map((line) => el("p", { className: "meta" }, line)),
      about,
      actions));
}

async function album(route, page) {
  const { album: info, duration, description, tracks } = await api.album(route.id);
  const save = saveButton(() => library.hasAlbum(info.id), () => library.toggleAlbum(info));
  page.append(
    hero({
      thumbnails: info.thumbnails,
      heading: info.title,
      lines: [artistLinks(info.artists), join(info.kind, info.year, `${tracks.length} songs`, duration)],
      description,
      actions: playButtons(tracks, save, downloadButtonFor(() => tracks)),
    }),
    songList(tracks, { numbered: true }));
}

async function artist(route, page) {
  const data = await api.artist(route.id);
  const info = data.artist;
  const start = data.top_songs.find((s) => s.available);
  page.append(hero({
    thumbnails: info.thumbnails,
    heading: info.name,
    lines: [join(info.audience, data.subscribers && `${data.subscribers} subscribers`)],
    description: data.description,
    round: true,
    actions: data.top_songs.length ? el("div", { className: "buttons-row" },
      button("Play", () => play(data.top_songs, 0, { shuffle: false }), { iconName: "play", className: "primary" }),
      start && button("Radio", () => radio(start), { iconName: "radio" })) : null,
  }));
  if (data.top_songs.length) {
    const all = data.songs_playlist_id &&
      textLink("All songs", () => go({ name: "playlist", id: data.songs_playlist_id }));
    page.append(el("section", {},
      el("div", { className: "heading" }, el("h2", { textContent: "Top songs" }), all),
      songList(data.top_songs)));
  }
  page.append(...[
    shelf("Albums", typed("album", data.albums)),
    shelf("Singles & EPs", typed("album", data.singles)),
    shelf("Fans might also like", typed("artist", data.related)),
  ].filter(Boolean));
}

async function playlist(route, page) {
  const data = await api.playlist(route.id);
  const songs = [];
  const list = el("div", { className: "list" });
  const add = (next) => {
    const offset = songs.length;
    songs.push(...next.items);
    list.append(...next.items.map((song, i) => songRow(song, () => play(songs, offset + i))));
    const more = loadMore(next.continuation, api.morePlaylistTracks, add);
    if (more) page.append(more);
  };
  const saved = {
    id: data.id,
    title: data.title,
    subtitle: join("Playlist", data.author),
    thumbnails: data.thumbnails,
  };
  // All of it, also the pages not scrolled to yet.
  const whole = async () => {
    const all = [...data.tracks.items];
    let token = data.tracks.continuation;
    try {
      while (token) {
        const next = await api.morePlaylistTracks(token);
        all.push(...next.items);
        token = next.continuation;
      }
    } catch (error) {
      fail(error);
    }
    return all;
  };
  page.append(
    hero({
      thumbnails: data.thumbnails,
      heading: data.title,
      lines: [join(data.author, data.track_count && `${data.track_count} songs`)],
      description: data.description,
      actions: playButtons(songs, saveButton(() => library.hasPlaylist(data.id), () => library.togglePlaylist(saved)),
        downloadButtonFor(whole)),
    }),
    list);
  add(data.tracks);
}

export const views = {
  home, explore, category, search, album, artist, playlist,
  library: libraryView, local: localPlaylist, import: importView,
};

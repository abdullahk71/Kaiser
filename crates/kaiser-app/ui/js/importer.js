// Bringing playlists over. The page is kept alive by the router, so an import
// carries on while you browse elsewhere.
import { accounts, onAccounts } from "./accounts.js";
import { api } from "./api.js";
import { bone, button, el, icon, join, skeleton, toast } from "./dom.js";
import { library } from "./library.js";
import { go } from "./router.js";
import { openSettings } from "./settings.js";

let linkBox = null;
let waiting = "";
let redraw = () => {};

// Accounts whose playlists can be picked from.
const SOURCES = [
  {
    kind: "google", iconName: "video", title: "From your YouTube account", section: "YouTube",
    connect: "Connect YouTube", about: "Sign in with Google to copy your liked music and playlists",
    likedRow: "Liked music", likedName: "YouTube liked music",
    playlists: () => api.googlePlaylists(), songs: (id, name) => api.googleSongs(id, name),
  },
  {
    kind: "spotify", iconName: "note", title: "From your Spotify account", section: "Spotify",
    connect: "Connect Spotify", about: "Connect Spotify to pick from your own playlists and liked songs",
    likedRow: "Liked songs", likedName: "Spotify liked songs",
    playlists: () => api.spotifyPlaylists(), songs: (id, name) => api.spotifySongs(id, name),
  },
];
onAccounts((kind) => redraw(kind));

// Used when a link is pasted into the search box.
export function prefill(link) {
  waiting = link;
  if (linkBox) linkBox.value = link;
}

export async function importView(_, page) {
  const link = el("input", {
    type: "url",
    className: "field",
    value: waiting,
    placeholder: "Spotify or YouTube Music playlist link",
    ariaLabel: "Playlist link",
  });
  linkBox = link;
  const file = el("input", { type: "file", accept: ".csv,.json", hidden: true });
  const jobs = el("div");
  const controls = el("div", { className: "buttons-row" });
  const start = button("Import link", () => form.requestSubmit(), { iconName: "import", className: "primary" });
  const choose = button("Choose a file", () => file.click());
  const form = el("form", { className: "import-form" }, link, start, choose, file);

  let queue = []; // one entry per playlist still being matched
  let running = false;
  let stopping = false;

  async function work() {
    running = true;
    stopping = false;
    controls.replaceChildren(button("Stop", () => (stopping = true)));
    while (queue.length) {
      const problem = await match(queue[0]);
      if (problem) {
        running = false;
        controls.replaceChildren(button("Continue", work, { className: "primary" }));
        queue[0].status.textContent = problem;
        return;
      }
      queue.shift();
    }
    running = false;
    controls.replaceChildren();
  }

  // Returns why it stopped, or nothing when the playlist is done.
  async function match(job) {
    const { list } = job;
    let failures = 0;
    while (job.at < list.tracks.length) {
      if (stopping) return save(job, "Stopped.");
      const track = list.tracks[job.at];
      try {
        const song = await api.findSong(track);
        failures = 0;
        if (song) job.found.push(song);
        else job.missing.append(el("li", { textContent: [track.title || track.video_id, track.artists.join(", ")].filter(Boolean).join(" — ") }));
      } catch (error) {
        // Trying again at once only makes a block last longer.
        if (++failures >= 3 || String(error).includes("too many")) return save(job, `Stopped: ${error}.`);
        continue;
      }
      job.at++;
      job.bar.value = job.at;
      job.status.textContent = `${job.at} of ${list.tracks.length} checked, ${job.found.length} found`;
    }
    await save(job);
    job.status.textContent = job.found.length
      ? `Saved ${job.found.length} of ${list.tracks.length} songs.`
      : "None of these songs were found, so nothing was saved.";
    if (job.missing.children.length) job.details.hidden = false;
  }

  async function save(job, reason) {
    const { name } = job.list;
    const before = library.local.find((p) => p.name === name);
    // Never let a half-done import shrink an earlier, fuller one.
    if (job.found.length && !(reason && before && before.songs.length > job.found.length)) {
      await library.addLocal(name, job.found);
      const id = library.local.find((p) => p.name === name)?.id;
      job.open.replaceChildren(button("Open playlist", () => go({ name: "local", id }), { iconName: "play" }));
    }
    return reason && `${reason} ${job.found.length} songs saved so far.`;
  }

  function add(list) {
    const job = {
      list,
      at: 0,
      found: [],
      bar: el("progress", { max: list.tracks.length || 1, value: 0 }),
      status: el("p", { className: "empty", textContent: "Waiting…" }),
      missing: el("ul", { className: "missing" }),
      open: el("div"),
    };
    job.details = el("details", { hidden: true }, el("summary", { textContent: "Songs not found" }), job.missing);
    jobs.append(el("section", { className: "job" },
      el("h2", { textContent: list.name }),
      job.bar,
      job.status,
      list.truncated && el("p", { className: "warning", textContent: `Only the first ${list.tracks.length} songs could be read. A file export has all of them.` }),
      job.details,
      job.open));
    queue.push(job);
  }

  // While one import runs, the next waits its turn behind it.
  async function begin(read) {
    try {
      const lists = await read();
      if (!running && !queue.length) jobs.replaceChildren();
      lists.forEach(add);
      if (!running) await work();
    } catch (error) {
      toast(String(error));
    }
  }

  // A connected account's playlists, each a button away.
  function accountSection(from) {
    const node = el("section", { className: "mine" });
    let listed; // whose playlists are on screen

    function row(iconName, name, about, id) {
      return el("div", { className: "source" },
        icon(iconName),
        el("div", { className: "text" },
          el("div", { className: "title", textContent: name }),
          el("div", { className: "sub", textContent: about })),
        button("Import", async (pressed) => {
          pressed.disabled = true;
          await begin(async () => [await from.songs(id, id ? name : from.likedName)]);
          pressed.disabled = false;
        }));
    }

    async function show({ again = false } = {}) {
      const { name } = accounts[from.kind];
      if (name === listed && !again) return;
      listed = name;
      const head = el("div", { className: "heading" }, el("h2", { textContent: from.title }));
      if (!name) {
        node.replaceChildren(head,
          el("p", { className: "empty", textContent: from.about }),
          el("div", { className: "buttons-row" },
            button(from.connect, () => openSettings(from.section), { iconName: from.iconName })));
        return;
      }
      head.append(button("Reload", () => show({ again: true }), { className: "quiet" }));
      node.replaceChildren(head, skeleton(bone("sk-line"), bone("sk-line short")));
      try {
        const found = await from.playlists();
        if (listed !== name) return;
        node.replaceChildren(head, el("div", { className: "sources" },
          row("heart", from.likedRow, "Everything you liked", null),
          found.map((playlist) => row(from.iconName, playlist.name,
            join(playlist.songs !== null && `${playlist.songs} songs`, playlist.owner), playlist.id))));
      } catch (error) {
        node.replaceChildren(head, el("p", { className: "empty", textContent: String(error) }));
      }
    }

    show();
    return { kind: from.kind, node, show };
  }

  const mine = SOURCES.map(accountSection);
  redraw = (kind) => mine.find((section) => section.kind === kind)?.show();
  const refresh = () => mine.forEach((section) => section.show());

  form.onsubmit = (event) => {
    event.preventDefault();
    const pasted = link.value.trim();
    if (pasted) begin(async () => [await api.importLink(pasted)]);
  };
  file.onchange = () => {
    const [chosen] = file.files;
    file.value = "";
    if (chosen) begin(async () => api.importFile(chosen.name, await chosen.text()));
  };

  page.append(
    el("h1", { textContent: "Import" }),
    el("p", { className: "empty", textContent: "Bring your playlists from Spotify or YouTube Music. Songs are matched one by one, about one a second, slower after the first 60 so YouTube does not block searching." }),
    form,
    controls,
    jobs,
    ...mine.map((section) => section.node),
    el("section", { className: "help" },
      el("h2", { textContent: "What works" }),
      el("ul", {},
        el("li", { textContent: "A public Spotify playlist or album link (Spotify shows only the first 100 songs this way)." }),
        el("li", { textContent: "A public or unlisted YouTube Music playlist link." }),
        el("li", { textContent: "Private playlists and liked songs: connect your account, or use a file. Spotify’s “Download your data” gives Playlist1.json and YourLibrary.json; CSV exports and Google Takeout playlist files work too." }))));
  return refresh;
}

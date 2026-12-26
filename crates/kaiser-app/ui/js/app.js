// The frame around the pages: navigation, search box, player bar and panel.
import { loadAccounts, onAccounts } from "./accounts.js";
import { api } from "./api.js";
import * as backdrop from "./backdrop.js";
import "./discord.js";
import { $, art, clock, el, icon, join, names, phone, picture, setIcon, toast } from "./dom.js";
import { prefill } from "./importer.js";
import { library } from "./library.js";
import * as logo from "./logo.js";
import { offline } from "./offline.js";
import * as output from "./output.js";
import "./frame.js";
import * as songMenu from "./menu.js";
import { takeBack } from "./phone.js";
import * as playback from "./player.js";
import { markDownload, toggleDownload } from "./cards.js";
import { prefs } from "./prefs.js";
import * as queue from "./queue.js";
import { restore } from "./resume.js";
import { openSettings } from "./settings.js";
import * as sleep from "./sleep.js";
import * as stage from "./stage.js";
import * as theme from "./theme.js";
import { back, current, forgetPages, go, onNavigate, setViews, slim } from "./router.js";
import { views } from "./views.js";

const { player } = playback;
const audio = player.audio;

for (const node of document.querySelectorAll("[data-icon]")) node.prepend(icon(node.dataset.icon));
document.documentElement.classList.toggle("phone", phone);

// ---- the mark ------------------------------------------------------------

// In the corner and on the window, in the colour of the song.
let iconTimer;
theme.watch(({ accent }) => {
  $("mark").innerHTML = logo.svg(accent);
  clearTimeout(iconTimer);
  // Skipping through songs changes it several times a second.
  iconTimer = setTimeout(() => api.setWindowIcon(logo.pixels(accent, 48), 48).catch(() => {}), 150);
});

// ---- navigation ----------------------------------------------------------

let lastSearch = { name: "search", query: "", kind: "all" };

$("nav").onclick = (event) => {
  const section = event.target.closest("[data-section]")?.dataset.section;
  if (!section) return;
  if (section === "search") {
    if (current()?.route.name !== "search") go(lastSearch);
    $("query").focus();
  } else if (current()?.route.name === section) {
    $("content").scrollTo({ top: 0, behavior: "smooth" });
  } else {
    go({ name: section });
  }
};
$("back").onclick = back;
$("open-settings").onclick = () => openSettings();

onNavigate(() => {
  stage.close();
  const route = current().route;
  if (route.name === "search" && route.query) lastSearch = route;
  if (route.name === "search") $("query").value = route.query;
  const section = { category: "explore", local: "library" }[route.name] ?? route.name;
  for (const node of $("nav").querySelectorAll("[data-section]")) {
    node.classList.toggle("active", node.dataset.section === section);
  }
  mark();
});

// Show which song is playing and which are liked, wherever they appear.
function mark() {
  const id = player.song?.video_id;
  for (const node of document.querySelectorAll("[data-video]")) node.classList.toggle("playing", node.dataset.video === id);
  for (const node of document.querySelectorAll("[data-like]")) node.classList.toggle("on", library.isLiked(node.dataset.like));
  for (const node of document.querySelectorAll("[data-download]")) markDownload(node);
}

// ---- search box ----------------------------------------------------------

let typing;
let suggestionNumber = 0;

function hideSuggestions() {
  clearTimeout(typing);
  suggestionNumber++;
  $("suggestions").hidden = true;
}

function submit(text) {
  const query = text.trim();
  hideSuggestions();
  if (!query) return;
  $("query").value = query;
  $("query").blur();
  if (/open\.spotify\.com\/|^spotify:/.test(query)) {
    prefill(query);
    return go({ name: "import" });
  }
  const list = query.match(/youtube\.com\/.*[?&]list=([\w-]+)/);
  if (list) return go({ name: "playlist", id: list[1] });
  go({ name: "search", query, kind: "all" });
}

// One line under the search box. `pick` runs on a click, or Enter once the
// arrow keys have reached it.
function option(pick, ...content) {
  return el("li", {
    pick: () => {
      hideSuggestions();
      $("query").blur();
      pick();
    },
    onmousedown: (event) => {
      event.preventDefault();
      if (event.button === 0) event.currentTarget.pick();
    },
  }, ...content);
}

function result(item) {
  const artist = item.type === "artist";
  const sub = artist
    ? join("Artist", item.audience)
    : join(names(item.artists), item.plays);
  const node = option(
    () => (artist ? go({ name: "artist", id: item.id }) : playback.radio(item)),
    picture(item.thumbnails, 40, artist ? "round" : ""),
    el("div", { className: "text" },
      el("div", { className: "title", textContent: artist ? item.name : item.title }),
      el("div", { className: "sub", textContent: sub })));
  if (!artist) {
    node.dataset.video = item.video_id;
    node.song = item;
  }
  return node;
}

function offer(input, results) {
  const all = option(() => submit(input), el("span", { textContent: `All results for “${input}”` }));
  all.className = "all";
  $("suggestions").replaceChildren(...results.map(result), all);
  $("suggestions").hidden = false;
}

$("search").onsubmit = (event) => {
  event.preventDefault();
  const picked = $("suggestions").hidden ? null : $("suggestions").querySelector(".selected");
  if (picked) return picked.pick();
  submit($("query").value);
};

$("query").oninput = () => {
  hideSuggestions();
  const input = $("query").value.trim();
  if (!input || input.includes("://")) return;
  const number = suggestionNumber;
  const stale = () => number !== suggestionNumber;
  typing = setTimeout(async () => {
    const found = await api.suggestions(input).catch(() => null);
    if (stale()) return;
    const results = (found?.results ?? []).filter((item) => library.recommends(item));
    if (results.some((item) => item.type === "song")) return offer(input, results);
    // For some words YouTube only completes the text, or offers only videos. A
    // search has the songs, but is asked for only once the typing has stopped.
    if (input.length < 3) return;
    typing = setTimeout(async () => {
      const songs = await api.search("songs", input).catch(() => null);
      if (stale() || !songs?.items.length) return;
      offer(input, songs.items.slice(0, 5).map((song) => ({ type: "song", ...song })));
    }, 400);
  }, 200);
};

$("query").onkeydown = (event) => {
  if (event.key === "Escape") return hideSuggestions();
  const items = [...$("suggestions").children];
  if ($("suggestions").hidden || !["ArrowDown", "ArrowUp"].includes(event.key)) return;
  event.preventDefault();
  const at = items.findIndex((li) => li.classList.contains("selected"));
  const move = event.key === "ArrowDown" ? 1 : -1;
  const next = at < 0 && move < 0 ? items.length - 1 : (at + move + items.length) % items.length;
  items.forEach((li, i) => li.classList.toggle("selected", i === next));
  items[next].scrollIntoView({ block: "nearest" });
};
$("query").onblur = hideSuggestions;

// ---- player bar ----------------------------------------------------------

$("play").onclick = playback.toggle;
$("next").onclick = playback.next;
$("previous").onclick = playback.previous;
$("shuffle").onclick = () => playback.setShuffle(!player.shuffle);
$("repeat").onclick = playback.cycleRepeat;
$("now-like").onclick = () => player.song && library.toggleLike(player.song);
$("now-download").onclick = () => player.song && toggleDownload(player.song);

let seeking = false;

const length = () => audio.duration || player.song?.duration_seconds || 0;

function progress() {
  if (document.hidden) return; // drawn again when the window is back
  const duration = length();
  if (!seeking) {
    $("seek").value = duration ? Math.round((player.position / duration) * 1000) : 0;
    $("elapsed").textContent = clock(player.position);
  }
  $("total").textContent = clock(duration) || "0:00";
  $("seek").style.setProperty("--filled", `${$("seek").value / 10}%`);
}

$("seek").oninput = () => {
  seeking = true;
  $("elapsed").textContent = clock(($("seek").value / 1000) * length());
  $("seek").style.setProperty("--filled", `${$("seek").value / 10}%`);
};
$("seek").onchange = () => {
  const at = ($("seek").value / 1000) * length();
  seeking = false;
  if (length()) playback.seek(at);
};
for (const event of ["timeupdate", "durationchange", "emptied"]) audio.addEventListener(event, progress);

function volume() {
  const silent = audio.muted || audio.volume === 0;
  setIcon($("mute"), silent ? "muted" : "volume");
  $("volume").value = audio.muted ? 0 : Math.round(audio.volume * 100);
  $("volume").style.setProperty("--filled", `${$("volume").value}%`);
}
audio.volume = Number(localStorage.getItem("volume") ?? 1);
$("volume").oninput = () => {
  // Read first: unmuting redraws the slider with the volume of before.
  const level = $("volume").value / 100;
  audio.muted = false;
  audio.volume = level;
  localStorage.setItem("volume", level);
};
$("mute").onclick = () => (audio.muted = !audio.muted);
audio.addEventListener("volumechange", volume);

function refreshPlayer() {
  const song = player.song;
  $("player").hidden = !song;
  document.body.classList.toggle("idle", !song);
  $("now-title").textContent = song?.title ?? "Nothing playing";
  $("now-artist").textContent = song ? names(song.artists) : "";
  const src = song ? art(song.thumbnails, 56) : "";
  $("cover").hidden = !src;
  if (src && $("cover").src !== src) $("cover").src = src;
  $("now-like").disabled = !song;
  $("now-download").hidden = !song;
  if (song) {
    $("now-download").dataset.download = song.video_id;
    markDownload($("now-download"));
  }
  $("now-like").classList.toggle("on", !!song && library.isLiked(song.video_id));
  setIcon($("play"), player.playing ? "pause" : "play");
  $("play").classList.toggle("busy", player.loading);
  $("seek").disabled = !song || player.loading;
  $("shuffle").classList.toggle("on", player.shuffle);
  $("repeat").classList.toggle("on", player.repeat !== "off");
  $("repeat").classList.toggle("one", player.repeat === "one");
  $("repeat").title = `Repeat: ${player.repeat}`;
  progress();
  stage.refresh();
  if (!document.hidden) backdrop.show(song ?? library.recent[0]);
  if (!$("panel").hidden) queue.render();
  mark();
}

// ---- side panel ----------------------------------------------------------

function openPanel() {
  $("panel").hidden = false;
  document.body.classList.add("panel-open");
  queue.render();
  mark();
  $("queue").querySelector(".playing")?.scrollIntoView({ block: "center" });
}

function closePanel() {
  $("panel").hidden = true;
  document.body.classList.remove("panel-open");
}

$("open-queue").onclick = () => {
  // Over the full-screen view the button brings the queue forward, not away.
  if (stage.isOpen()) {
    stage.close();
    openPanel();
  } else if ($("panel").hidden) openPanel();
  else closePanel();
};
$("close-panel").onclick = closePanel;

// ---- sleep timer ---------------------------------------------------------

const SLEEP = [[0, "Off"], [15, "15 minutes"], [30, "30 minutes"], [45, "45 minutes"], [60, "1 hour"],
  ["end", "End of this song"]];
const sleepMenu = $("sleep-menu");

function sleepLabel() {
  const state = sleep.state();
  if (!state) return "Sleep timer";
  return state.end ? "Stops after this song" : `Stops in ${state.minutes} min`;
}

const closeSleep = () => (sleepMenu.hidden = true);

// Above its button, wherever the player has put that.
function openMenu(menu, button, ...items) {
  menu.replaceChildren(...items);
  const at = button.getBoundingClientRect();
  menu.style.right = `${Math.max(8, innerWidth - at.right - 60)}px`;
  menu.style.bottom = `${innerHeight - at.top + 14}px`;
  menu.hidden = false;
}

const choice = (label, on, pick) =>
  el("button", { type: "button", role: "menuitem", className: on ? "on" : "", textContent: label, onclick: pick });

$("open-sleep").onclick = () => {
  if (!sleepMenu.hidden) return closeSleep();
  const state = sleep.state();
  openMenu(sleepMenu, $("open-sleep"), el("strong", { textContent: sleepLabel() }), ...SLEEP.map(([value, label]) =>
    choice(label, (value === "end" && state?.end) || (value === 0 && !state), () => {
      sleep.set(value);
      closeSleep();
      if (value) toast(sleepLabel());
    })));
};
$("open-sleep").onpointerenter = () => ($("open-sleep").title = sleepLabel());
sleep.onChange(() => {
  $("open-sleep").classList.toggle("on", !!sleep.state());
  $("open-sleep").title = sleepLabel();
});
// ---- output device -------------------------------------------------------

const outputMenu = $("output-menu");
const closeOutput = () => (outputMenu.hidden = true);
$("open-output").hidden = !output.supported;
$("open-output").onclick = async () => {
  if (!outputMenu.hidden) return closeOutput();
  const found = await output.devices().catch(() => []);
  openMenu(outputMenu, $("open-output"), el("strong", { textContent: "Play on" }), ...found.map((device) =>
    choice(device.label, device.id === output.selected().id, () => {
      closeOutput();
      output.select(device).catch((error) => toast(`Cannot play there: ${error.message}`));
    })));
};

document.addEventListener("pointerdown", (event) => {
  if (!event.target.closest("#sleep-menu, #open-sleep")) closeSleep();
  if (!event.target.closest("#output-menu, #open-output")) closeOutput();
});

// ---- full-screen view ----------------------------------------------------

function toggleStage() {
  if (stage.isOpen()) stage.close();
  else if (!stage.open()) toast("Play a song first.");
}
$("open-lyrics").onclick = toggleStage;
// So does a click on the player itself, anywhere that is not a control. The path
// is asked, not the target: a button's icon is swapped by the click, and the old
// one, which was the target, is no longer inside anything.
$("player").onclick = (event) => {
  const control = event.composedPath().some((node) => node.matches?.("button, input, .progress, .extras"));
  if (player.song && !control) toggleStage();
};

// ---- the phone's back button ---------------------------------------------

// False when there is nothing to close or go back from.
window.kaiserBack = () => {
  if (songMenu.dismiss()) return true;
  if ($("settings").open) $("settings").close();
  else if (!$("suggestions").hidden) $("query").blur();
  else if (!sleepMenu.hidden) closeSleep();
  else if (stage.isOpen()) stage.close();
  else if (!$("panel").hidden) closePanel();
  else if (!$("back").disabled) back();
  else return false;
  return true;
};

// ---- keyboard ------------------------------------------------------------

document.addEventListener("keydown", (event) => {
  if ($("settings").open) return; // the popup handles its own keys
  const typingText = event.target.matches("input:not([type=range])");
  if (event.key === "/" && !typingText) {
    event.preventDefault();
    $("query").focus();
  } else if (event.key === "Escape") {
    if (!sleepMenu.hidden) return closeSleep();
    if (!outputMenu.hidden) return closeOutput();
    stage.close();
  } else if (event.code === "Space" && event.target === document.body) {
    event.preventDefault();
    playback.toggle();
  } else if (event.altKey && event.key === "ArrowLeft") {
    back();
  }
});

// ---- start ---------------------------------------------------------------

window.addEventListener("unhandledrejection", (event) => toast(String(event.reason)));
player.onChange(refreshPlayer);
// A song pointed at is likely to be played next, so its stream is looked up
// ahead of the click.
let aimed = null;
let aiming;
for (const area of [$("content"), $("suggestions")]) {
  area.addEventListener("pointerover", (event) => {
    // A finger lands on songs while scrolling past them; that asks for nothing.
    if (event.pointerType === "touch") return;
    const node = event.target.closest("[data-video]:not(.unavailable)");
    const id = node?.dataset.video ?? null;
    if (id === aimed) return;
    aimed = id;
    clearTimeout(aiming);
    if (id) aiming = setTimeout(() => playback.warm(id), 200);
  });
  area.addEventListener("pointerleave", () => {
    aimed = null;
    clearTimeout(aiming);
  });
}

// The page on screen may show the library itself.
function refreshPage(changed) {
  const entry = current();
  if (["home", "library"].includes(entry?.route.name)) {
    entry.refresh?.(false, changed);
    mark();
  }
}

let missed = false; // the library changed while nobody was looking
library.onChange((changed) => {
  refreshPlayer();
  if (document.hidden) missed = true;
  else refreshPage(changed);
});

offline.onChange(() => {
  if (document.hidden) return;
  mark();
  if (current()?.route.name === "library") current().refresh?.(false, ["offline"]);
});

// Out of sight, the page is not redrawn, and after a while the pages behind the
// one on screen are dropped.
let unseen;
document.addEventListener("visibilitychange", () => {
  clearTimeout(unseen);
  if (document.hidden) {
    unseen = setTimeout(slim, 30000);
    return;
  }
  if (missed) refreshPage();
  missed = false;
  refreshPlayer();
});

// The icon by the clock.
api.onTray((ask) => ({ toggle: playback.toggle, next: playback.next, previous: playback.previous })[ask]?.());
api.setCloseToTray(prefs.tray);

setViews(views);
await Promise.all([library.load(), offline.load()]);
volume();
restore();
takeBack();
refreshPlayer();
// Without a connection, what is on the device is what there is.
go(!navigator.onLine && offline.songs.length ? { name: "library", tab: "offline" } : { name: "home" });
// Once starting up is over.
setTimeout(offline.sync, 20000);
// Signing in or out changes what YouTube answers.
onAccounts((kind, changed) => kind === "youtube" && changed && forgetPages());
loadAccounts();
// Carrying on is the likeliest first click.
const first = player.song ?? library.recent[0];
if (first) playback.warm(first.video_id);

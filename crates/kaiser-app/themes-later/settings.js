// Settings: a popup over the app. Sections down the side, grouped, and a
// search across all of them; each option says what it does, with its control
// beside it.
import { accounts, onAccounts, setAccount } from "./accounts.js";
import { api } from "./api.js";
import * as discord from "./discord.js";
import { $, button, clock, el, icon, picture } from "./dom.js";
import * as equalizer from "./equalizer.js";
import { library } from "./library.js";
import { offline } from "./offline.js";
import { player } from "./player.js";
import { prefs, setPref } from "./prefs.js";
import * as resume from "./resume.js";
import { go } from "./router.js";
import * as theme from "./theme.js";

// One option. A `wide` control goes under the words instead of beside them.
const setting = (name, about, control, { wide = false, note } = {}) =>
  ({ name, about, control, wide, note });

function toggle(name, on, change) {
  const node = el("input", { type: "checkbox", className: "switch", role: "switch", checked: on, ariaLabel: name });
  node.onchange = () => change(node.checked);
  return node;
}

const pref = (key, name, about) =>
  setting(name, about, toggle(name, prefs[key], (on) => setPref(key, on)));

// ---- listening -------------------------------------------------------------

function playback() {
  const crossfade = el("select", { className: "field", ariaLabel: "Crossfade" },
    [0, 3, 6, 9, 12].map((seconds) =>
      el("option", { value: seconds, textContent: seconds ? `${seconds} seconds` : "Off, gapless" })));
  crossfade.value = prefs.crossfade;
  crossfade.onchange = () => setPref("crossfade", Number(crossfade.value));
  const keep = el("select", { className: "field", ariaLabel: "Download most played" },
    [0, 10, 25, 50, 100].map((songs) => el("option", { value: songs, textContent: songs ? `${songs} songs` : "Off" })));
  keep.value = prefs.keepOffline;
  keep.onchange = () => {
    setPref("keepOffline", Number(keep.value));
    offline.sync();
  };
  const items = [
    pref("autoplay", "Autoplay", "Keep playing similar songs when the queue ends."),
    pref("preload", "Get songs ready early",
      "Look a song up when you point at it, and the next one in the queue, so it starts without a gap."),
    setting("Crossfade", "Fade each song into the next one.", crossfade),
    setting("Download most played", "Keep the songs you play most on this device, about 4 MB each.", keep),
    setting("Pick up where you left off", "Open with the same queue, at the same place in the song.",
      toggle("Pick up where you left off", prefs.resume, (on) => {
        setPref("resume", on);
        resume.save();
      })),
  ];
  // Phones keep an app running by their own rules.
  if (!/Android|iPhone|iPad/.test(navigator.userAgent)) {
    items.push(setting("Keep playing when closed",
      "Closing the window leaves Kaiser by the clock. Quit it from the icon there.",
      toggle("Keep playing when closed", prefs.tray, (on) => {
        setPref("tray", on);
        api.setCloseToTray(on);
      })));
  }
  return items;
}

// What was marked "not interested".
function suggestions() {
  const kinds = { song: "Song", artist: "Artist, with their songs and albums", album: "Album", playlist: "Playlist" };
  const videos = pref("videos", "Music videos",
    "Off keeps recommendations to songs with album covers, as a video’s thumbnail can show anything.");
  if (!library.hidden.length) {
    return [videos, setting("Nothing hidden",
      "Point at something on Home and press the cross to stop it being suggested.", null)];
  }
  return [videos, ...library.hidden.map((item) => setting(item.name, kinds[item.kind],
    button("Show again", async () => {
      await library.toggleHidden(item);
      render();
    })))];
}

function lyrics() {
  const size = el("select", { className: "field", ariaLabel: "Lyrics size" },
    ["small", "medium", "large"].map((value) =>
      el("option", { value, textContent: value[0].toUpperCase() + value.slice(1) })));
  size.value = prefs.lyricsSize;
  size.onchange = () => setPref("lyricsSize", size.value);
  return [
    pref("follow", "Follow the song", "Scroll the lyrics along with the music. Off leaves them where you put them."),
    setting("Lyrics size", "How big the words are on the full-screen player.", size),
  ];
}

function equalizerSettings() {
  const { on, preset, gains } = equalizer.state();
  const power = toggle("Equalizer", on, (next) => equalizer.set({ on: next }));
  const presets = el("select", { className: "field", ariaLabel: "Preset" },
    [...Object.keys(equalizer.PRESETS), "Custom"].map((name) => el("option", { value: name, textContent: name })));
  presets.value = preset;
  presets.onchange = () => {
    const chosen = equalizer.PRESETS[presets.value];
    if (!chosen) return;
    equalizer.set({ on: true, preset: presets.value, gains: [...chosen] });
    render();
  };

  const label = (hertz) => (hertz < 1000 ? `${hertz}` : `${hertz / 1000}k`);
  const decibels = (value) => (value > 0 ? `+${value}` : `${value}`);
  const bands = equalizer.BANDS.map((hertz, i) => {
    const value = el("output", { textContent: decibels(gains[i]) });
    const slider = el("input", {
      type: "range", min: -equalizer.LIMIT, max: equalizer.LIMIT, step: 1, value: gains[i],
      ariaLabel: `${label(hertz)} hertz, in decibels`,
    });
    // Not redrawn here, which would end the drag.
    slider.oninput = () => {
      const next = [...equalizer.state().gains];
      next[i] = Number(slider.value);
      equalizer.set({ on: true, preset: "Custom", gains: next });
      value.textContent = decibels(next[i]);
      presets.value = "Custom";
      power.checked = true;
    };
    return el("div", { className: "band" }, value, el("div", {}, slider), el("span", { textContent: label(hertz) }));
  });

  return [
    setting("Equalizer", "Shape the sound. While on, songs are passed through the app to do it.", power),
    setting("Preset", "A starting point. Moving a slider makes it your own.", presets),
    setting("Bands", "Low sounds on the left, high on the right, from 12 decibels down to 12 up.",
      el("div", { className: "bands" }, bands), { wide: true }),
  ];
}

// ---- look ------------------------------------------------------------------

function themes() {
  // A small drawing of a theme in its own colours.
  function themeCard(item) {
    const node = el("button", {
      type: "button",
      className: `theme${item === theme.current() ? " active" : ""}${item.glass ? " frosted" : ""}`,
      ariaPressed: String(item === theme.current()),
      onclick: () => {
        theme.select(item.id);
        render();
      },
    },
    el("span", { className: "preview" }, el("i"), el("i"), el("i"), el("i")),
    el("span", { textContent: item.name }));
    for (const [key, value] of Object.entries(item.colors)) node.style.setProperty(`--p-${key}`, value);
    return node;
  }

  function swatch(color) {
    const node = el("button", {
      type: "button",
      className: `swatch${theme.accent() === color ? " active" : ""}`,
      title: color,
      ariaLabel: `Accent ${color}`,
      onclick: () => {
        theme.setAccent(color);
        render();
      },
    });
    node.style.background = color;
    return node;
  }

  const any = el("input", {
    type: "color",
    value: theme.accent() ?? theme.current().colors.accent,
    title: "Any colour",
    ariaLabel: "Any accent colour",
  });
  any.oninput = () => theme.setAccent(any.value);
  any.onchange = render;

  return [
    setting("Theme", "Changes every colour of the app at once.",
      el("div", { className: "themes" }, [...theme.PRESETS, ...theme.custom()].map(themeCard)), { wide: true }),
    setting("Accent colour", theme.isGlass()
      ? "Sheesha takes its colours from the song. Picking one here holds on to it instead."
      : "The colour of buttons, highlights and the logo, on top of the theme.",
      el("div", { className: "swatches" }, theme.ACCENTS.map(swatch), any,
        button("Theme’s own", () => {
          theme.setAccent(null);
          render();
        })), { wide: true }),
  ];
}

function yourTheme() {
  const fresh = () => button("New theme from this one", () => {
    theme.create();
    render();
  }, { iconName: "save", className: "primary" });

  if (!theme.isCustom()) {
    return [setting("Make your own theme",
      theme.isGlass()
        ? "It begins as a solid copy of Sheesha, without the blurred cover."
        : `It begins as a copy of “${theme.current().name}”, the one in use.`, fresh())];
  }
  const current = theme.current();
  const name = el("input", { className: "field", value: current.name, maxLength: 40, ariaLabel: "Theme name" });
  name.onchange = () => {
    theme.rename(name.value);
    render();
  };
  const parts = theme.PARTS.map(([key, label]) => {
    const input = el("input", { type: "color", value: current.colors[key] });
    input.oninput = () => theme.setColor(key, input.value);
    return el("label", { className: "part" }, input, el("span", { textContent: label }));
  });
  let sure = false;
  const remove = button("Delete theme", (node) => {
    if (!sure) {
      sure = true;
      node.querySelector("span").textContent = "Click again to delete";
      return;
    }
    theme.remove();
    render();
  });
  return [
    setting("Name", "How it is listed under Themes.", name),
    setting("Colours", "Click a box to change that part. Text stays readable by itself.",
      el("div", { className: "parts" }, parts), { wide: true }),
    setting("Copy or delete", "A copy starts from these colours.",
      el("div", { className: "buttons-row" }, fresh(), remove), { wide: true }),
  ];
}

// ---- connections -----------------------------------------------------------

const busy = { google: false, spotify: false, youtube: false };
const notes = { google: "", spotify: "", youtube: "" };
let googleSecret = ""; // typed, kept only while the app runs

// Runs a sign-in or sign-out and says how it went.
async function account(kind, waiting, action) {
  busy[kind] = true;
  notes[kind] = waiting;
  redraw();
  try {
    setAccount(kind, await action(), { changed: true });
    notes[kind] = "";
  } catch (error) {
    notes[kind] = String(error);
  }
  busy[kind] = false;
  redraw();
}

const note = (kind) => el("p", { role: "status", className: "warning", textContent: notes[kind] });

function spotifySettings() {
  const { name, redirect } = accounts.spotify;
  if (name) {
    return [setting(`Connected as ${name}`, "Your playlists and liked songs are on the Import page.",
      el("div", { className: "buttons-row" },
        button("Open Import", () => {
          dialog.close();
          go({ name: "import" });
        }, { iconName: "import", className: "primary" }),
        button("Disconnect", () => account("spotify", "", api.spotifyDisconnect))),
      { note: note("spotify") })];
  }
  const field = el("input", {
    className: "field", value: localStorage.getItem("spotifyClientId") ?? "", maxLength: 64,
    placeholder: "Client ID", ariaLabel: "Spotify Client ID", spellcheck: false,
  });
  field.oninput = () => localStorage.setItem("spotifyClientId", field.value.trim());
  const address = el("div", { className: "buttons-row" },
    el("code", { textContent: redirect }),
    button("Copy", (node) => navigator.clipboard.writeText(redirect)
      .then(() => (node.querySelector("span").textContent = "Copied"))));
  const connect = busy.spotify
    ? button("Cancel", () => api.spotifyCancel())
    : button("Connect", () => account("spotify", "Waiting for you to sign in in the browser",
      () => api.spotifyConnect(field.value)), { className: "primary" });
  return [
    setting("Client ID",
      "Needed once. At developer.spotify.com/dashboard create an app that uses the Web API, then copy its "
      + "Client ID here. Spotify asks the app’s owner to have Premium.", field),
    setting("Redirect URI", "Add this address to your Spotify app, exactly as written.", address, { wide: true }),
    setting("Your account",
      "Your browser opens Spotify’s own sign-in. Kaiser can only read your playlists and liked songs.",
      connect, { note: note("spotify") }),
  ];
}

const openImport = () => button("Open Import", () => {
  dialog.close();
  go({ name: "import" });
}, { iconName: "import", className: "primary" });

const avatar = (photo) => (photo.length ? picture(photo, 36, "avatar") : null);

// Signing in with Google in the browser: playlists and liked music.
function googleSettings() {
  const { name, photo } = accounts.google;
  if (name) {
    return [setting(`Signed in as ${name}`, "Your liked music and playlists are on the Import page.",
      el("div", { className: "buttons-row" },
        avatar(photo), openImport(),
        button("Disconnect", () => account("google", "", api.googleDisconnect))),
      { note: note("google") })];
  }
  const id = el("input", {
    className: "field", value: localStorage.getItem("googleClientId") ?? "", placeholder: "Client ID",
    ariaLabel: "Google Client ID", spellcheck: false,
  });
  id.oninput = () => localStorage.setItem("googleClientId", id.value.trim());
  const secret = el("input", {
    type: "password", className: "field", value: googleSecret, placeholder: "Client secret",
    ariaLabel: "Google client secret", autocomplete: "off",
  });
  secret.oninput = () => (googleSecret = secret.value);
  const signIn = busy.google
    ? button("Cancel", () => api.googleCancel())
    : button("Sign in", () => account("google", "Waiting for you to sign in in the browser",
      () => api.googleConnect(id.value, googleSecret)), { className: "primary" });
  return [
    setting("Sign in with Google",
      "Your browser opens Google’s own page, where you pick the account you are already signed in to. "
      + "Kaiser may only read your playlists and likes.", signIn, { note: note("google") }),
    setting("Client ID",
      "Needed once. At console.cloud.google.com make a project, switch on “YouTube Data API v3”, then create "
      + "an OAuth client of the type Desktop app.", id),
    setting("Client secret",
      "Shown with the Client ID. While the project is in Testing, add your Gmail under Test users; Google "
      + "then asks you to sign in again every 7 days.", secret),
  ];
}

// The whole YouTube Music session, which only the browser's cookies give.
function cookieSettings() {
  const { name, photo } = accounts.youtube;
  if (name) {
    return [setting(`Full account: ${name}`,
      "Home, search and radios are your account’s own, and its playlists are in Library. "
      + "Audio is still fetched without your account.",
      el("div", { className: "buttons-row" },
        avatar(photo), button("Disconnect", () => account("youtube", "", api.youtubeDisconnect))),
      { note: note("youtube") })];
  }
  const cookie = el("input", {
    type: "password", className: "field", placeholder: "Cookie header", ariaLabel: "Cookie header",
    autocomplete: "off",
  });
  const paste = button("Use cookies", () => {
    const value = cookie.value;
    cookie.value = "";
    account("youtube", "Checking", () => api.youtubePaste(value));
  });
  paste.disabled = busy.youtube;
  return [
    setting("Your own home and radios (optional)",
      "Google gives apps no official way to these. You can hand Kaiser your browser’s cookies instead, but "
      + "that is against YouTube’s terms and could get the account limited.",
      button("Open YouTube Music", () => api.openYoutubeMusic())),
    setting("Cookies",
      "On that page press F12, open Network, reload, pick a youtubei request and copy its Cookie header. "
      + "Treat it like a password.",
      el("div", { className: "buttons-row" }, cookie, paste), { wide: true, note: note("youtube") }),
  ];
}

const youtubeSettings = () => [...googleSettings(), ...cookieSettings()];

// ---- discord ----------------------------------------------------------------

const SAMPLE = { title: "Song title", artists: [{ name: "Artist" }], album: { name: "Album" }, thumbnails: [] };
const HEADS = { 0: "Playing", 2: "Listening to", 3: "Watching", 5: "Competing in" };

// Roughly what others will see, drawn from the choices as they are made.
function discordPreview() {
  const card = el("div", { className: "presence", ariaLabel: "Preview" });
  const draw = () => {
    const look = discord.settings();
    const song = player.song ?? SAMPLE;
    const { details, state, hover } = discord.words(song);
    const length = song.duration_seconds ?? 215;
    const text = (value, tag = "span") => value && el(tag, { textContent: value });
    card.replaceChildren(
      el("p", { className: "head", textContent: `${HEADS[look.kind]} Kaiser` }),
      el("div", { className: "body" },
        look.art ? picture(song.thumbnails, 72) : el("span", { className: "placeholder" }),
        el("div", { className: "lines" },
          text(details, "strong"),
          text(state),
          look.art && text(hover),
          look.time && el("div", { className: "bar" },
            el("span", { textContent: "0:42" }), el("i"), el("span", { textContent: clock(length) })))),
      ...[look.button && look.label.trim(), look.support && "Support the creator"]
        .filter(Boolean)
        .map((label) => el("span", { className: "link-button", textContent: label })));
  };
  draw();
  return { card, draw };
}

function discordSettings() {
  const look = discord.settings();
  const preview = discordPreview();
  const change = (values) => {
    discord.save(values);
    preview.draw();
  };
  const status = el("p", { role: "status", className: "warning" });
  discord.watch((text) => (status.textContent = text));

  const words = (key, name, about, maxLength = 128) => {
    const input = el("input", { className: "field", value: look[key], maxLength, ariaLabel: name });
    input.oninput = () => change({ [key]: input.value });
    return setting(name, about, input);
  };
  const pick = (key, name, about, choices) => {
    const select = el("select", { className: "field", ariaLabel: name },
      choices.map(([value, label]) => el("option", { value, textContent: label })));
    select.value = look[key];
    select.onchange = () => change({ [key]: Number(select.value) });
    return setting(name, about, select);
  };
  const part = (key, name, about) => setting(name, about, toggle(name, look[key], (on) => change({ [key]: on })));

  const name = "Show what I am listening to";
  return [
    setting(name, "Anyone who can see your Discord activity will see it.",
      toggle(name, look.on, (on) => change({ on })), { note: status }),
    setting("Preview", "Discord draws it a little differently, and hides your own button from you.",
      preview.card, { wide: true }),
    words("line1", "First line", "{title}, {artist} and {album} are replaced by those of the song."),
    words("line2", "Second line", "Any text of your own can go around them."),
    words("line3", "Third line", "Shown with the cover, so it needs the cover art."),
    pick("kind", "Heading", "The word in front of the application’s name.",
      [[2, "Listening to"], [0, "Playing"], [3, "Watching"], [5, "Competing in"]]),
    pick("status", "Member list", "What stands under your name in a server. Discord may keep showing the app name.",
      [[0, "App name"], [2, "First line"], [1, "Second line"]]),
    part("art", "Cover art", "The picture of the song."),
    part("time", "Time bar", "How far into the song you are."),
    part("button", "Song button", "A link others can press to open the song in YouTube Music."),
    words("label", "Button text", "Up to 32 letters.", 32),
    part("support", "Support the creator", "A second button that opens Kaiser’s page on GitHub."),
    part("links", "Clickable title and cover",
      "The title opens the song, the artist their page and the cover the album. Older Discord versions ignore it."),
    part("paused", "Keep showing while paused", "Off takes the status down as soon as you pause."),
    setting("Start over", "Put the lines and switches back as they were.", button("Reset look", () => {
      discord.resetLook();
      render();
    })),
  ];
}

// ---- app -------------------------------------------------------------------

const keys = (...labels) => el("span", { className: "keys" }, labels.map((label) => el("kbd", {}, label)));

const shortcuts = () => [
  setting("Play or pause", "While no button or text box is selected.", keys("Space")),
  setting("Search", "Jump to the search box, here or in the app.", keys("/")),
  setting("Back", "To the page before.", keys("Alt", el("span", { role: "img", ariaLabel: "Left arrow" }, icon("back")))),
  setting("Close", "Settings, the full-screen player or the suggestions.", keys("Esc")),
];

const about = () => [
  setting("Kaiser", "An unofficial music player for YouTube Music. Neither YouTube nor Spotify endorses it.", null),
  setting("Your library", "Likes, playlists and history stay on this computer. Connecting an account is optional.", null),
];

// ---- the window ------------------------------------------------------------

const GROUPS = [
  ["Listening", [
    { name: "Playback", icon: "playback", items: playback },
    { name: "Equalizer", icon: "settings", items: equalizerSettings },
    { name: "Lyrics", icon: "lyrics", items: lyrics },
    { name: "Suggestions", icon: "close", items: suggestions },
  ]],
  ["Look", [
    { name: "Themes", icon: "palette", items: themes },
    { name: "Your theme", icon: "edit", items: yourTheme },
  ]],
  ["Connections", [
    { name: "YouTube", icon: "video", items: youtubeSettings },
    { name: "Spotify", icon: "note", items: spotifySettings },
    { name: "Discord", icon: "chat", items: discordSettings },
  ]],
  ["App", [
    { name: "Keyboard shortcuts", icon: "keyboard", items: shortcuts },
    { name: "About", icon: "info", items: about },
  ]],
];
const SECTIONS = GROUPS.flatMap(([, sections]) => sections);

const dialog = $("settings");
const find = $("settings-find");
let chosen = SECTIONS[0];

const row = ({ name, about: words, control, wide, note }) =>
  el("div", { className: `setting${wide ? " wide" : ""}` },
    el("div", { className: "words" },
      el("strong", { textContent: name }),
      el("p", { textContent: words }),
      note),
    control);

const box = (items) => el("div", { className: "group" }, items.map(row));

// Draws the chosen section, or what the search finds.
function render() {
  const pane = $("settings-pane");
  const query = find.value.trim().toLowerCase();
  const scroll = pane.scrollTop;
  for (const node of $("settings-kinds").querySelectorAll("button")) {
    node.setAttribute("aria-current", String(!query && node.dataset.name === chosen.name));
  }
  $("settings-here").textContent = query ? "Search" : chosen.name;

  if (!query) pane.replaceChildren(box(chosen.items()));
  else {
    const found = SECTIONS.flatMap((section) => {
      const items = section.items().filter((item) =>
        `${section.name} ${item.name} ${item.about}`.toLowerCase().includes(query));
      return items.length ? [el("h3", { textContent: section.name }), box(items)] : [];
    });
    pane.replaceChildren(...(found.length ? found : [el("p", { className: "empty", textContent: "No setting matches." })]));
  }
  pane.scrollTop = scroll;
}

function show(section) {
  chosen = section;
  find.value = "";
  render();
  $("settings-pane").scrollTop = 0;
}

$("settings-kinds").replaceChildren(...GROUPS.flatMap(([title, sections]) => [
  el("p", { className: "group-name", textContent: title }),
  ...sections.map((section) => {
    const node = el("button", { type: "button", onclick: () => show(section) },
      icon(section.icon), el("span", { textContent: section.name }));
    node.dataset.name = section.name;
    return node;
  }),
]));

// For what finishes later, when the window may be closed again.
const redraw = () => dialog.open && render();
onAccounts(redraw);

// `section` is the name of the one to open at.
export function openSettings(section) {
  chosen = SECTIONS.find((s) => s.name === section) ?? chosen;
  find.value = "";
  render();
  dialog.showModal();
  // Or the first thing in the window takes the focus and looks chosen.
  $("settings-kinds").querySelector("[aria-current=true]").focus();
}

find.oninput = () => {
  render();
  $("settings-pane").scrollTop = 0;
};

dialog.onkeydown = (event) => {
  if (event.key === "/" && !event.target.matches("input:not([type=checkbox], [type=color])")) {
    event.preventDefault();
    find.focus();
  } else if (event.key === "Escape" && event.target === find && find.value) {
    // The first Escape empties the search; the next closes.
    event.preventDefault();
    find.value = "";
    render();
  }
};

$("settings-close").onclick = () => dialog.close();
// A click that both starts and ends outside the popup closes it, so that a
// text selection dragged past the edge does not.
let pressedOutside = false;
// The braces matter: a handler that returns false cancels the press, and then
// lists do not open, sliders do not drag and boxes take no cursor.
dialog.onpointerdown = (event) => {
  pressedOutside = event.target === dialog;
};
dialog.onclick = (event) => {
  if (pressedOutside && event.target === dialog) dialog.close();
};

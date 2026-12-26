// Which song a radio is started from. The radio of a video is mostly more
// videos, so for one the song itself is looked up first.
import { api } from "./api.js";
import { cache } from "./cache.js";
import { isVideo, names } from "./dom.js";
import { prefs } from "./prefs.js";

const found = cache(100);

async function songOf(video) {
  // "Artist - Title (Official Video)" is looked for as "Artist - Title".
  const title = video.title.replace(/[([{].*?[)\]}]/g, " ").trim();
  const by = names(video.artists.slice(0, 1));
  const query = title.toLowerCase().includes(by.toLowerCase()) ? title : `${title} ${by}`;
  const page = await api.search("songs", query);
  return page.items[0]?.video_id ?? video.video_id;
}

export function seedFor(song) {
  if (prefs.videos || !isVideo(song.thumbnails)) return Promise.resolve(song.video_id);
  return found.get(song.video_id, () => songOf(song));
}

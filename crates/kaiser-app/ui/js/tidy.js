// Takes the emoji out of names that come from elsewhere, so that the app stays
// clean however a video or playlist was titled. ©, ® and ™ are kept.
const EMOJI = /(?:(?![©®™])\p{Extended_Pictographic}|\p{Regional_Indicator})(?:[\uFE0F\u20E3\u{1F3FB}-\u{1F3FF}\u{E0020}-\u{E007F}]|\u200D\p{Extended_Pictographic})*|\uFE0F?\u20E3/gu;
const NAMES = new Set(["title", "name", "description", "subtitle", "author"]);

export function plain(text) {
  const cleaned = text.replace(EMOJI, "");
  if (cleaned === text) return text;
  // A name that was nothing but emoji is left as it was.
  return cleaned.replace(/ {2,}/g, " ").replace(/\(\s*\)|\[\s*\]/g, "").trim() || text;
}

// Cleans the names anywhere in an answer, in place.
export function tidy(value) {
  if (Array.isArray(value)) value.forEach((item, i) => (value[i] = typeof item === "string" ? plain(item) : tidy(item)));
  else if (value && typeof value === "object") {
    for (const [key, item] of Object.entries(value)) {
      if (typeof item !== "string") tidy(item);
      else if (NAMES.has(key)) value[key] = plain(item);
    }
  }
  return value;
}

// Answers worth keeping for a while, but not all of them for ever: past
// `limit`, the one unused the longest goes. Failures are not kept.
export function cache(limit) {
  const kept = new Map();
  return {
    get(key, ask) {
      let answer = kept.get(key);
      // Taken out and put back, which moves it to the newest end.
      kept.delete(key);
      if (!answer) {
        answer = ask();
        answer.catch(() => kept.delete(key));
      }
      kept.set(key, answer);
      if (kept.size > limit) kept.delete(kept.keys().next().value);
      return answer;
    },
    forget: (key) => kept.delete(key),
  };
}

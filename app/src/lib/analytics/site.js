// Group app code locations. Never hash exception messages, arbitrary URLs or stack text.
/** @param {string} [place] */
export function codeSite(place) {
  const match = /^(?:[\w-]+\/)*([\w.-]+\.(?:js|mjs|rs|ts|svelte):\d{1,7}(?::\d{1,7})?)$/.exec(place ?? '');
  if (!match) return 0;
  let hash = 2166136261;
  for (const char of match[1]) hash = Math.imul(hash ^ char.charCodeAt(0), 16777619);
  return hash >>> 0;
}

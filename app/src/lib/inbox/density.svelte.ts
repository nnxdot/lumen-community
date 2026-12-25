// Round 23 (lane inbox, Sam's 9, "A compact list"): the list's density on this device, Comfortable (two lines a
// thread) or Compact (one line: title, last line, time, agent mark). Kept in this device's storage as the other display
// settings are (ui/spent-pref.svelte.ts), never sent to the engine. Compact also follows the theme's density, since
// its spacing is Tailwind's (`--spacing`), which `density` scales.
export type Density = "comfortable" | "compact";
const KEY = "lumen.listDensity";

function read(): Density {
  try {
    return localStorage.getItem(KEY) === "compact" ? "compact" : "comfortable";
  } catch {
    return "comfortable";
  }
}

export const listDensity = $state({ v: read() });

export function setDensity(v: Density) {
  listDensity.v = v;
  try {
    if (v === "compact") localStorage.setItem(KEY, "compact");
    else localStorage.removeItem(KEY);
  } catch {
    /* a page with no storage keeps it for this visit only */
  }
}

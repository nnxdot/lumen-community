// Round 26 (lane head, item 38): where the preview's page has been, so Back and Forward are dim when there is nowhere
// to go. The page's own script says each address it shows (`href`); a step back or forward is the address before or
// after the one shown, whoever took it (the bar's keys or the page itself), and any other is a new step that drops
// what was ahead. A reload says the same address again and changes nothing. Kept per pane, from its first page.
export interface PvHistory {
  list: string[];
  at: number;
}

/** Most addresses kept; the oldest go first. */
const KEEP = 100;

export const freshHistory = (): PvHistory => ({ list: [], at: -1 });

/** The history once the page shows `href`. */
export function stepHistory(h: PvHistory, href: string): PvHistory {
  if (h.at >= 0 && h.list[h.at] === href) return h;
  if (h.at > 0 && h.list[h.at - 1] === href) return { list: h.list, at: h.at - 1 };
  if (h.at + 1 < h.list.length && h.list[h.at + 1] === href) return { list: h.list, at: h.at + 1 };
  const list = [...h.list.slice(0, h.at + 1), href].slice(-KEEP);
  return { list, at: list.length - 1 };
}

export const canBack = (h: PvHistory) => h.at > 0;
export const canForward = (h: PvHistory) => h.at >= 0 && h.at < h.list.length - 1;

/** The address's parts as the bar draws them: the host in the text colour, the port quieter, the path after it. */
export function addressParts(short: string): { host: string; port: string; path: string } | null {
  const m = /^([^/:?#\s]+)(:\d+)?([/?#].*)?$/.exec(short);
  return m ? { host: m[1], port: m[2] ?? '', path: m[3] ?? '' } : null;
}

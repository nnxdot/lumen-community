// A web link opened outside Lumen: the system's browser in the app, a new tab in a browser. A module of its own so a
// screen that only opens links (Settings' account and agents' flows) does not load the whole of work.svelte.ts
// (round 9, lane fix: Settings' cap).
import { getShell, knownShell } from '../shell/index';

export function openLink(url: string) {
  if (!/^https?:\/\//.test(url)) return;
  // In the app, the system's browser; in a browser, a new tab, opened in the click's own turn.
  const s = knownShell;
  if (s) void s.openLink(url);
  else void getShell().then((x) => x.openLink(url));
}

// Round 15, lane visuals (part 9): a place in a reply's map opens in the system's maps app, only on a press, and
// nothing is fetched to draw the card's plate. Android: a `geo:` link, which Android hands to the maps app the person
// chose. A Mac: Apple's maps address, which macOS opens in Maps. Windows and Linux: OpenStreetMap in the browser
// (Windows' own Maps app is retired). In a browser: the same page in a new tab.
import type { App } from '../state/app.svelte';
import { getShell, knownShell } from '../shell/index';

const n = (x: number) => (Math.round(x * 1e6) / 1e6).toString();

/** The link that opens a place, for this device's system. `label` is a reply's words: only ever a query's value. */
export function placeLink(os: string, lat: number, lon: number, label = ''): string | null {
  if (!Number.isFinite(lat) || !Number.isFinite(lon) || Math.abs(lat) > 90 || Math.abs(lon) > 180) return null;
  const q = encodeURIComponent(label.slice(0, 200)).replace(/\(/g, '%28').replace(/\)/g, '%29');
  if (os === 'android') return `geo:${n(lat)},${n(lon)}?q=${n(lat)},${n(lon)}${label ? `(${q})` : ''}`;
  if (os === 'mac' || os === 'ios') return `https://maps.apple.com/?ll=${n(lat)},${n(lon)}${label ? `&q=${q}` : ''}`;
  return `https://www.openstreetmap.org/?mlat=${n(lat)}&mlon=${n(lon)}#map=15/${n(lat)}/${n(lon)}`;
}

export function openPlace(app: App, lat: number, lon: number, label = '') {
  // A phone's system is its own (app.os names a computer's keys); told the way the shell tells it.
  const ua = typeof navigator === 'undefined' ? '' : navigator.userAgent;
  const os = /Android/i.test(ua) ? 'android' : /iPhone|iPad/i.test(ua) ? 'ios' : app.os;
  const url = placeLink(os, lat, lon, label);
  if (!url) return;
  const s = knownShell;
  if (s) void s.openLink(url);
  else void getShell().then((x) => x.openLink(url));
}

// Round 17 (github): GitHub's pictures (avatars, a README's and a comment's pictures) come through the engine, which
// fetches them from GitHub's own hosts only and keeps them; the app never reaches the internet for one. Each address is
// asked once a session and kept as a blob URL; a picture the engine can't fetch stays its words.
// Round 18: at most four asked at once (a long page asked for every one of them together), each read from its base64
// in one native call where the webview has one.
import type { App } from '../../state/app.svelte';

const kept = new Map<string, Promise<string | null>>();
const AT_ONCE = 4;
let going = 0;
const waiting: (() => void)[] = [];
const turn = () => (going < AT_ONCE ? (going++, Promise.resolve()) : new Promise<void>((r) => waiting.push(r)).then(() => void going++));
const done = () => {
  going--;
  waiting.shift()?.();
};

/** GitHub's own picture hosts (as the engine's `ghlook.rs` `host_ok`, which decides). */
export const ghPicture = (url: string) =>
  /^https:\/\/((avatars|raw|user-images|private-user-images|camo|objects|media)\.githubusercontent\.com\/|github\.com\/([^/?#]+\.png([?#]|$)|user-attachments\/assets\/|[^/]+\/[^/]+\/(raw|blob)\/))/i.test(url.trim());

/** A login's avatar at `px` CSS pixels (asked at twice that, for a sharp picture). */
export const avatarUrl = (login: string, px = 20) => `https://avatars.githubusercontent.com/${encodeURIComponent(login)}?s=${Math.min(460, px * 2)}`;

function bytes(b64: string): Uint8Array {
  const from = (Uint8Array as unknown as { fromBase64?: (s: string) => Uint8Array }).fromBase64;
  if (from) return from(b64);
  const bin = atob(b64);
  const b = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) b[i] = bin.charCodeAt(i);
  return b;
}

export function ghImage(app: App, url: string): Promise<string | null> {
  let p = kept.get(url);
  if (!p) {
    p = !app.has('gh-look') || !ghPicture(url)
      ? Promise.resolve(null)
      : turn()
          .then(() => app.engine.call('gh.image', { url }))
          .then(
            (x) => URL.createObjectURL(new Blob([bytes(x.data) as BlobPart], { type: x.mime })),
            () => null,
          )
          .finally(done);
    kept.set(url, p);
  }
  return p;
}

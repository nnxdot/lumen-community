// Round 17 (github): a GitHub link in a finished message (an issue, a pull request, a repository, full or short) as a
// chip: its kind's icon, its state in GitHub's colour, its title as its tooltip (and after it, where the message gives
// none). One `gh.peek` call for a message's links, after it is written (never while it streams); nothing is fetched
// where the engine is older or GitHub isn't signed in, and the links stay plain links then.
import type { App } from '../../state/app.svelte';
import { readGh } from './gh-ref';
import type { GhPeek } from '../../protocol/types-github';
import { WGK } from './words-ghlook';
import { whenNear } from './gh-near';
import './ghlook.css';
import './ghchips.css';

const known = new Map<string, GhPeek | null>();
const keyOf = (repo: string, n?: number) => `${repo.toLowerCase()}#${n ?? ''}`;

// Round 18: every message's links are asked together, as they come near the screen: one queue for the whole page, at
// most 16 a call and two calls at once, nothing asked twice (a pull request with 300 comments made 300 calls at once,
// each up to 16 `gh api` runs on the computer).
type Ref = { repo: string; number?: number };
const asked = new Map<string, Promise<void>>();
const queue: { key: string; ref: Ref; done: () => void }[] = [];
let calls = 0;
let soon = false;
function pump(app: App) {
  soon = false;
  while (calls < 2 && queue.length) {
    const batch = queue.splice(0, 16);
    calls++;
    void app.engine
      .call('gh.peek', { refs: batch.map((x) => x.ref) })
      .then(
        (r) => r.items.forEach((p) => known.set(keyOf(p.repo, p.number), p)),
        // Signed out, or an older engine: the links stay links (and are asked again next time).
        () => batch.forEach((x) => asked.delete(x.key)),
      )
      .finally(() => {
        calls--;
        batch.forEach((x) => x.done());
        pump(app);
      });
  }
}
function ask(app: App, key: string, ref: Ref): Promise<void> {
  let p = asked.get(key);
  if (!p) {
    p = new Promise<void>((done) => queue.push({ key, ref, done }));
    asked.set(key, p);
    if (!soon) {
      soon = true;
      queueMicrotask(() => pump(app));
    }
  }
  return p;
}

export async function chips(app: App, root: HTMLElement) {
  if (!app.has('gh-look')) return;
  const links = [...root.querySelectorAll<HTMLAnchorElement>('a[href*="github.com/"]:not(.ghchip)')]
    .map((a) => ({ a, at: readGh(a.getAttribute('href') ?? '') }))
    .filter((x): x is { a: HTMLAnchorElement; at: NonNullable<ReturnType<typeof readGh>> } => !!x.at && (x.at.k === 'pr' || x.at.k === 'issue' || (x.at.k === 'repo' && !x.a.hash)) && !x.a.closest('pre, code'));
  if (!links.length) return;
  await new Promise<void>((r) => whenNear(root, r));
  const todo = [...new Map(links.filter((x) => !known.has(keyOf(x.at.repo, x.at.n))).map((x) => [keyOf(x.at.repo, x.at.n), { repo: x.at.repo, ...(x.at.n ? { number: x.at.n } : {}) }])).entries()].slice(0, 16);
  await Promise.all(todo.map(([k, ref]) => ask(app, k, ref)));
  for (const { a, at } of links) {
    const p = known.get(keyOf(at.repo, at.n));
    if (!p || p.kind === 'none' || !a.isConnected) continue;
    a.classList.add('ghchip');
    a.dataset.ghk = p.kind;
    if (p.state) a.dataset.ghs = p.state;
    const words = (a.textContent ?? '').trim();
    const label = [p.kind === 'repo' ? WGK.kind.repo : `${WGK.kind[p.kind]}${p.state ? ` · ${WGK.state[p.state]}` : ''}`, p.title].filter(Boolean).join(': ');
    a.setAttribute('aria-description', label);
    a.dataset.tip = label;
    // The title after the link, where the message doesn't say it already (her picture 12: "#13968 — React Hooks").
    let next = a.nextSibling;
    while (next && (next.nodeType === Node.COMMENT_NODE || !(next.textContent ?? '').trim())) next = next.nextSibling;
    const after = (next?.textContent ?? '').trimStart();
    if (p.title && p.kind !== 'repo' && !/^[—–-]/.test(after) && !words.includes(p.title)) a.dataset.ght = p.title.length > 60 ? `${p.title.slice(0, 58)}…` : p.title;
  }
}

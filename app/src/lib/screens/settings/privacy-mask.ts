// Hide personal info (SHELL-35; Lumen's Redactor, ui/thread/Support.kt): while it is on, what the page shows has the
// home folder, email addresses and anything shaped like a key or a token masked, for screen sharing and screenshots.
// It works on what is drawn, in one place, so every screen and every lane's piece is covered without knowing them:
// the words of the page's text nodes are masked as they appear and as they change (a MutationObserver: it runs only
// when the page changes, never on a timer, and its work is done before the browser paints, so the real words never
// show). The words the app keeps are not touched: a Copy key copies the real text, as in Lumen. Not masked: what is
// typed in a field (it is the person's own, as they type it) and the terminal (xterm draws its own rows).
//
// Loaded only while the setting is on (prefs-r9.ts, start-r9.ts); nothing of it is in the first script.

type Rule = [RegExp, string | ((m: string) => string)];
/** Lumen's last rule took any run of 40 such characters, which also took a long path (src/lib/screens/…): a token is
 *  read here as a run of 40 or more with a digit, a capital and a small letter in it and at most two slashes. */
const tokenish = (m: string) => (/\d/.test(m) && /[A-Z]/.test(m) && /[a-z]/.test(m) && (m.match(/\//g)?.length ?? 0) <= 2 ? '••••••••' : m);
export const RULES: Rule[] = [
  // A home folder: /Users/name, /home/name, C:\Users\name (the rest of the path stays).
  [/\/(?:Users|home)\/[^/\s"'`<>]+/g, '~'],
  [/\b[A-Za-z]:\\Users\\[^\\\s"'`<>]+/g, '~'],
  [/[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}/g, '•••@•••'],
  [/\b(?:sk|pk|rk)-[A-Za-z0-9_-]{12,}/g, '••••••••'],
  [/\b(?:ghp|gho|ghu|ghs|ghr|github_pat)_[A-Za-z0-9_]{12,}/g, '••••••••'],
  [/\bxox[abposr]-[A-Za-z0-9-]{10,}/g, '••••••••'],
  [/\bAKIA[0-9A-Z]{16}\b/g, '••••••••'],
  [/\b[A-Za-z0-9+/_-]{40,}={0,2}/g, tokenish],
];

/** The text with every rule applied, or the same string when none matched. */
export function mask(text: string): string {
  let out = text;
  for (const [re, to] of RULES) {
    re.lastIndex = 0;
    if (re.test(out)) {
      re.lastIndex = 0;
      out = typeof to === 'string' ? out.replace(re, to) : out.replace(re, to);
    }
  }
  return out;
}

/** The real words of each text node this changed, to put back when it is turned off. */
const REAL = Symbol('lumen.real');
type Masked = Text & { [REAL]?: string };
const SKIP = 'input, textarea, select, [contenteditable], .xterm, script, style, noscript';

function touch(t: Masked) {
  const v = t.nodeValue ?? '';
  // Our own write coming back as a change: nothing to do.
  if (t[REAL] !== undefined && v === mask(t[REAL])) return;
  if (v.length < 6) return;
  const p = t.parentElement;
  if (!p || p.closest(SKIP)) return;
  const m = mask(v);
  if (m === v) {
    delete t[REAL];
    return;
  }
  t[REAL] = v;
  t.nodeValue = m;
  // Mask synchronously. Only the replacement, never the clear text, can animate.
  if (p.isConnected && p.animate && !p.closest('.conv') && document.documentElement.dataset.effects !== 'off'
    && !matchMedia('(prefers-reduced-motion: reduce)').matches) {
    p.animate([{opacity:0.55},{opacity:1}], {duration:160,easing:'ease-out'});
  }
}
function walk(root: Node) {
  if (root.nodeType === Node.TEXT_NODE) return touch(root as Masked);
  const w = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let n = w.nextNode(); n; n = w.nextNode()) touch(n as Masked);
}

let watch: MutationObserver | null = null;
export function startMask() {
  if (watch || typeof document === 'undefined') return;
  document.dispatchEvent(new Event('lumen-hide'));
  walk(document.body);
  watch = new MutationObserver((list) => {
    for (const r of list) {
      if (r.type === 'characterData') touch(r.target as Masked);
      else for (const n of r.addedNodes) walk(n);
    }
  });
  watch.observe(document.body, { subtree: true, childList: true, characterData: true });
  document.documentElement.setAttribute('data-hide', 'on');
}
export function stopMask() {
  if (!watch) return;
  watch.disconnect();
  watch = null;
  document.documentElement.removeAttribute('data-hide');
  const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let n = w.nextNode() as Masked | null; n; n = w.nextNode() as Masked | null) {
    if (n[REAL] !== undefined) {
      n.nodeValue = n[REAL];
      delete n[REAL];
    }
  }
}

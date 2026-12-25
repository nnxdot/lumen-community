// Settings search (round 23, polish 23): one list of results, each a setting with the pane and the section it is in
// ("Notifications › Quiet"), the typed words marked. Shared by the pop-up on a computer (SettingsDialog) and the
// phone's and the Fold's page (PSettings). FIND's entries are [label, words] or [label, words, section]: a lane adds
// its settings with the section they sit under, and they fit here as they are.

export type FindEntry = readonly [label: string, words: string, place?: string];

export type Hit = {
  /** The pane (a SettingsTab). */
  section: string;
  /** The setting's label, or null where the pane itself matched by its name or its line. */
  label: string | null;
  /** The section inside the pane the setting sits under. */
  place?: string;
  /** A matching project's Memory page has its own route, even for duplicate names. */
  memoryId?: string;
};

export function termsOf(q: string): string[] {
  return q.trim().toLowerCase().split(/\s+/).filter(Boolean);
}

const WORD_UNI = /[\p{L}\p{N}]/u;
function isWordChar(s: string, i: number): boolean {
  const cc = s.charCodeAt(i);
  if (cc < 128) return (cc >= 97 && cc <= 122) || (cc >= 48 && cc <= 57) || (cc >= 65 && cc <= 90);
  return WORD_UNI.test(s[i]);
}

/** Whether `term` occurs at a word start in `low` ("pace" finds Pace, not monospace). */
function hasAtWordStart(low: string, term: string): boolean {
  let pos = low.indexOf(term);
  while (pos >= 0) {
    if (isWordChar(low, pos) && (pos === 0 || !isWordChar(low, pos - 1))) return true;
    pos = low.indexOf(term, pos + 1);
  }
  return false;
}

export function matchesTerms(terms: readonly string[], text: string) {
  const low = text.toLowerCase();
  return terms.every(term => hasAtWordStart(low, term));
}

/** Keep navigation order within a match class. Exact destinations come first,
 *  followed by controls and finally matches in a pane's description. */
export function findSettings(
  q: string,
  sections: readonly string[],
  rowsOf: (section: string) => readonly FindEntry[],
  nameOf: (section: string) => string,
  lineOf: (section: string) => string,
  perPane = 6,
): Hit[] | null {
  const terms = termsOf(q);
  if (!terms.length) return null;
  const has = (s: string) => matchesTerms(terms, s);
  const out: Hit[] = [];
  const descriptions: Hit[] = [];
  const exact = q.trim().toLowerCase();
  for (const s of sections) {
    const name = nameOf(s);
    const paneMatch = has(name);
    const seen = new Set<string>();
    const found: (Hit & { label: string })[] = [];
    for (const [label, words, place] of rowsOf(s)) {
      // Older engines still manage servers in Tools. Prefer the dedicated pane when available.
      if (s === 'tools' && sections.includes('skills') && rowsOf('skills').some(row => row[0] === label)) continue;
      const row = `${label} ${words} ${place ?? ''}`;
      if (seen.has(label) || !has(paneMatch ? row : `${name} ${row}`)) continue;
      seen.add(label);
      found.push({ section: s, label, ...(place ? { place } : {}) });
    }
    if (paneMatch) out.push({ section: s, label: null });
    else if (!found.length && has(`${name} ${lineOf(s)}`)) descriptions.push({ section: s, label: null });
    // Rank before applying the phone limit so an exact row cannot be cut off.
    const score = (label: string) => label.toLowerCase() === exact ? 2 : Number(has(label));
    found.sort((a, b) => score(b.label) - score(a.label));
    out.push(...found.slice(0, perPane));
  }
  const rank = (h: Hit) => (h.label ?? nameOf(h.section)).toLowerCase() === exact ? 0 : 1;
  return out.sort((a, b) => rank(a) - rank(b)).concat(descriptions);
}

/** A text cut into the parts that hold a typed word (marked) and the rest, for <mark>. */
export function marks(text: string, q: string): { t: string; m: boolean }[] {
  const terms = termsOf(q);
  if (!terms.length || !text) return [{ t: text, m: false }];
  const low = text.toLowerCase();
  const len = text.length;
  const on = new Uint8Array(len);
  let any = false;
  for (let k = 0; k < terms.length; k++) {
    const t = terms[k];
    const tlen = t.length;
    let pos = low.indexOf(t);
    while (pos >= 0) {
      if (isWordChar(low, pos) && (pos === 0 || !isWordChar(low, pos - 1))) {
        const end = pos + tlen < len ? pos + tlen : len;
        for (let j = pos; j < end; j++) on[j] = 1;
        any = true;
      }
      pos = low.indexOf(t, pos + 1);
    }
  }
  if (!any) return [{ t: text, m: false }];
  const out: { t: string; m: boolean }[] = [];
  let i = 0;
  while (i < len) {
    const m = on[i] === 1;
    let j = i + 1;
    while (j < len && (on[j] === 1) === m) j++;
    out.push({ t: text.slice(i, j), m });
    i = j;
  }
  return out;
}

/** Where a result is: "Pane › Section", or the pane alone. */
export function whereOf(h: Hit, nameOf: (section: string) => string): string {
  return h.place ? `${nameOf(h.section)} › ${h.place}` : nameOf(h.section);
}


/** Brings a found row into the middle of its own scrolling pane, and only that pane: scrollIntoView would also move
 *  the dialog's outer boxes (overflow hidden), sliding the pane under its heading. */
export function bringIntoView(el: Element, pane: HTMLElement | undefined | null) {
  if (!pane) return;
  const r = el.getBoundingClientRect();
  const pr = pane.getBoundingClientRect();
  if (r.top >= pr.top && r.bottom <= pr.bottom) return;
  pane.scrollTo({ top: Math.max(0, pane.scrollTop + r.top - pr.top - Math.max(0, (pr.height - r.height) / 2)) });
}

/** Lazy sections can arrive after a search. Stop watching when the selection changes. */
export function revealSetting(pane: HTMLElement, label: string) {
  const want = label.toLowerCase();
  let marked: Element | undefined;
  const observer = new MutationObserver(locate);
  const timeout = setTimeout(() => observer.disconnect(), 4000);
  function locate() {
    const rows = pane.querySelectorAll<HTMLElement>('h4:not(.sr), summary, .sl, .swt b, .ah b, .pn b, dt, .opt b, [data-find], .abks button, .default-project, .pjht b, .access button');
    const text = (el: HTMLElement) => (el.dataset.find ?? el.textContent ?? '').trim().toLowerCase();
    const elements = [...rows];
    const el = elements.find(n => text(n) === want) ?? elements.find(n => text(n).startsWith(want));
    if (!el) return;
    observer.disconnect();
    clearTimeout(timeout);
    marked = el.closest('.srow, .fl, .opt, dt, [data-find]') ?? el;
    const disclosure = marked.closest('details');
    if (disclosure) disclosure.open = true;
    marked.classList.add('found');
    bringIntoView(marked, pane);
  }
  observer.observe(pane, { childList: true, subtree: true, characterData: true });
  locate();
  return () => {
    clearTimeout(timeout);
    observer.disconnect();
    marked?.classList.remove('found');
  };
}

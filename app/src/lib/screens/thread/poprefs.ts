// Round 27, lane thread: the message box's references to its "@" and "/" list (screens/ComposerPop.svelte).
// D2: with the "@" list open, an Android accessibility read of the screen crashed WebView 133's renderer.
// The message box names the list (aria-controls) and its highlighted row (aria-activedescendant) only by ids that are
// there: one list id per message box (two boxes side by side, a phone's pages kept under each other, no longer share
// `cpop`), named only while the list is drawn, and a row's id carries its item, so the box's reference changes when
// the row under it does (an index alone stayed the same while the list was filled again under it). The text box keeps
// its own role (HTML gives a textarea no combobox role); it takes the combobox pattern's references: aria-autocomplete
// "list", aria-controls, aria-activedescendant.

/** A short stable tag for an item's key, safe in an id. */
function tag(k: string): string {
  let h = 5381;
  for (let i = 0; i < k.length; i++) h = ((h << 5) + h + k.charCodeAt(i)) | 0;
  return (h >>> 0).toString(36);
}
/** The id of row `i` of the list `base`. */
export const optionId = (base: string, i: number, it: { key: string }) => `${base}-${i}-${tag(it.key)}`;
/** Whether the list is drawn (the message box draws it so). */
export const popShown = (pop: { kind: '@' | '/' } | null, items: readonly { key: string }[]) => !!pop && (items.length > 0 || pop.kind === '/');
/** The message box's references to the list: none unless it is drawn; the highlighted row only while it is there. */
export function popRefs(base: string, pop: { kind: '@' | '/' } | null, items: readonly { key: string }[], at: number): { controls?: string; active?: string } {
  if (!popShown(pop, items)) return {};
  const it = at >= 0 && at < items.length ? items[at] : undefined;
  return { controls: base, active: it ? optionId(base, at, it) : undefined };
}

/** Show the filename first, with just enough of the parent path to tell identical names apart. */
export function fileHints(items: readonly {kind:string; label:string}[]) {
  const paths = new Map<string, string[]>();
  const counts = new Map<string, number>();
  for (const item of items) {
    if (item.kind !== 'file' || paths.has(item.label)) continue;
    const parts = item.label.split(/[\\/]/);
    paths.set(item.label, parts);
    let suffix = '';
    for (let i=parts.length-1; i>=0; i--) {
      suffix = parts[i] + '/' + suffix;
      counts.set(suffix, (counts.get(suffix) ?? 0) + 1);
    }
  }
  const hints = new Map<string, {name:string; parent:string}>();
  for (const [path, parts] of paths) {
    const name = parts.pop()!;
    let i = parts.length;
    let suffix = name + '/';
    while (i && counts.get(suffix)! > 1) suffix = parts[--i] + '/' + suffix;
    hints.set(path, {name, parent: parts.slice(i).join('/')});
  }
  return hints;
}

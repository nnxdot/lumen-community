import type { App } from '../../state/app.svelte';
import type { ThreadDraft } from '../../state/thread-draft.svelte';
import { wrapSelection } from './inline-draft.ts';

type Origin = { path: string; line: number } | { terminal: string };
type Field = { insertPrompt?: (value: string) => void; read: () => { value: string; pos: number } | undefined; put: (value: string, pos: number) => void };
const fields = new WeakMap<ThreadDraft, Field>();
const origins = new WeakMap<ThreadDraft, Map<string, Origin>>();
const terminals = new WeakMap<ThreadDraft, (id: string) => boolean>();

export function activeField(draft: ThreadDraft, field: Field) {
  fields.set(draft, field);
  return () => { if (fields.get(draft) === field) fields.delete(draft); };
}

export function promptTarget(app: App) {
  const v = app.detail;
  if (!app.guest && !app.newOpen && v?.loaded && v.id === app.sel) return fields.get(v.composer)?.insertPrompt;
}

/** Append a visual selection only to the visible thread's editable draft. */
export function appendVisual(app: App, id: string, selection: string) {
  const view = app.detail;
  if (app.guest || app.newOpen || app.sel !== id || view?.id !== id || !view.loaded) return false;
  const field = fields.get(view.composer);
  const current = field?.read();
  if (!field || !current) return false;
  const value = current.value + (current.value ? '\n' : '') + selection;
  field.put(value, value.length);
  return true;
}

export function activeTerminal(draft: ThreadDraft, focus: (id: string) => boolean) {
  terminals.set(draft, focus);
  return () => { if (terminals.get(draft) === focus) terminals.delete(draft); };
}

export function forgetRemoved(draft: ThreadDraft, value: string) {
  const known = origins.get(draft);
  if (known) for (const key of known.keys()) if (!value.includes(key)) known.delete(key);
}

export function originOf(draft: ThreadDraft, raw: string) {
  const origin = origins.get(draft)?.get(raw);
  if (origin && 'terminal' in origin) return terminals.get(draft)?.(origin.terminal);
  return origin;
}

// A selection only enters its own thread, on an explicit press. Keep source navigation
// in memory on that draft. Pasted text and links cannot manufacture a file or terminal.
export function capture(app: App, id: string, selected: string, origin: Origin) {
  const view = app.detail;
  if (app.guest || app.newOpen || app.sel !== id || view?.id !== id || !view.loaded) return false;
  if (!selected.trim() || selected.length > 32000) {
    app.warn('Select between 1 and 32,000 characters to add to the draft.');
    return false;
  }
  const draft = view.composer, field = fields.get(draft);
  // A phone displays the terminal or file in place of the composer.
  const state = field ? field.read() : { value: draft.text, pos: draft.text.length };
  if (!state) return false;
  const excerpt = selected.replace(/\r\n?/g, '\n');
  const block = wrapSelection(excerpt, 0, excerpt.length, 'terminal' in origin ? 'terminal' : 'code')!.text.trimEnd();
  const before = state.value.slice(0, state.pos), after = state.value.slice(state.pos);
  const insert = (before && !before.endsWith('\n') ? '\n' : '') + block + (after.startsWith('\n') ? '' : '\n');
  const text = before + insert + after;
  if (text.length > 65536) {
    app.warn('Shorten the selection or draft first.');
    return false;
  }
  forgetRemoved(draft, state.value);
  const known = origins.get(draft) ?? new Map();
  known.set(block, origin);
  origins.set(draft, known);
  if (field) field.put(text, before.length + insert.length);
  else draft.edit(text);
  return true;
}

/** Read only selected code cells. Exclude line numbers and any selection outside this file. */
export function selectedCode(root?: HTMLElement) {
  const selection = window.getSelection();
  if (!root || !selection?.rangeCount || selection.isCollapsed) return;
  const range = selection.getRangeAt(0);
  if (!root.contains(range.commonAncestorContainer)) return;
  const cells = Array.from(root.querySelectorAll('.fcode .fl code')).filter(cell => range.intersectsNode(cell));
  if (!cells.length || cells.some(cell => cell.querySelector('.fcut'))) return;
  const line = Number(cells[0].previousElementSibling?.textContent);
  const value = cells.map(cell => {
    const part = document.createRange();
    part.selectNodeContents(cell);
    if (cell.contains(range.startContainer)) part.setStart(range.startContainer, range.startOffset);
    if (cell.contains(range.endContainer)) part.setEnd(range.endContainer, range.endOffset);
    return part.toString();
  }).join('\n');
  return { value, line };
}

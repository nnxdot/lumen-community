// Private to the Tauri channel. Edits refer to fields of the same frame, so an
// append never sends a second copy of the text or replaces an expanded step.
import type * as P from '../protocol/types';
import type { ThreadView } from './thread.svelte';

interface Version {
  from: number;
  rev: number;
}
interface Open extends Version {
  count: number;
  reuse: (number | null)[];
}
interface Page extends Version {
  take: number[];
  more: boolean;
}
export interface Changes {
  fields: string[];
  steps: number[] | null;
}
interface Edit extends Version {
  back: number;
  slot: number;
  start: number;
  trim: number;
  insert?: boolean;
  fields: string[];
  changed: Changes | null;
  pin: boolean;
  show: boolean;
}

function edit<T>(obj: object) {
  return (obj as { _thread?: T })._thread;
}

export function opened(detail: P.ThreadDetail) {
  const patch = edit<Open>(detail);
  // A reset may have joined several pages to this snapshot in showSelected.
  return patch?.count === detail.entries.length ? patch : undefined;
}

export function reuse(entries: P.Entry[], detail: P.ThreadDetail, rev: number) {
  const patch = opened(detail);
  if (!rev || patch?.from !== rev || patch.reuse.length !== detail.entries.length) return;
  const indices = patch.reuse.map((n) => (n === null ? undefined : entries.length - 1 - n));
  if (indices.every((pos, j) => pos === undefined || entries[pos]?.id === detail.entries[j].id)) return indices;
}

export function page(result: P.Reply<'thread.entries'>, rev: number) {
  const patch = edit<Page>(result);
  return rev && patch?.from === rev ? patch : undefined;
}

export function assignFields(target: object, source: object, fields: string[]) {
  for (const k of fields) {
    if (Object.hasOwn(source, k) && k !== '__proto__') Reflect.set(target, k, Reflect.get(source, k));
  }
}

// Reading 200 individual lines back through Svelte proxies on every
// append is expensive. Cache a plain window only while its projection is
// still the same array. A snapshot or a fallback write invalidates it.
const windows = new WeakMap<P.Step, { projected: string[]; lines: string[] }>();

// The projection has no event queue or asynchronous IPC of its own. Apply an
// edit synchronously only to the exact revision and object it was made for.
export function applyEdit(
  view: ThreadView,
  f: P.EventFrame,
  rev: number,
  merge: (i: number, e: P.Entry, changes: Changes | null) => void,
): number {
  // Rust sends the frequent step changes as [from, rev, back, slot, fields].
  // The original event is still complete for other listeners and fallback.
  if (f.event === 'step') {
    const patch = edit<[number, number, number, number, string[] | null]>(f);
    if (!patch || patch[0] !== rev) return 0;
    const row = view.entries[view.entries.length - 1 - patch[2]];
    if (row?.type !== 'agent' || row.id !== f.data.entryId) return 0;
    const step = f.data.step;
    const slot = patch[3];
    if (patch[4] === null) {
      if (row.steps.length !== slot) return 0;
      row.steps.push(step);
    } else {
      const old = row.steps[slot];
      if (old?.id !== step.id) return 0;
      assignFields(old, step, patch[4]);
    }
    return patch[1];
  }
  const p = edit<Edit>(f);
  if (!p || p.from !== rev) return 0;
  const i = view.entries.length - 1 - p.back;
  const row = view.entries[i];
  switch (f.event) {
    case 'entry': {
      const e = f.data.entry;
      if (p.insert) {
        view.suggestion = undefined;
        view.entries.push(e);
      } else {
        if (row?.id !== e.id) return 0;
        merge(i, e, p.changed);
      }
      break;
    }
    case 'entry.text':
      if (row?.type !== 'agent' || row.id !== f.data.entryId || row.text.length !== p.start) return 0;
      row.text += f.data.append;
      break;
    case 'step.output': {
      if (row?.type !== 'agent' || row.id !== f.data.entryId) return 0;
      const step = row.steps[p.slot];
      if (step?.id !== f.data.stepId || (step.output?.length ?? 0) !== p.start) return 0;
      const prev = windows.get(step);
      const out =
        prev && prev.projected === step.output && prev.lines.length === p.start ? prev.lines : (step.output ?? []);
      const lines = p.trim >= p.start ? f.data.lines.slice(p.trim - p.start) : out.slice(p.trim).concat(f.data.lines);
      step.output = lines;
      windows.set(step, { projected: step.output, lines });
      break;
    }
    case 'plan':
      if (row?.type !== 'agent' || row.id !== f.data.entryId) return 0;
      row.plan = f.data.plan;
      // A refreshed snapshot may omit the offset while the displayed row
      // retains it. Preserve the first position across that refresh.
      if (p.pin && row.planAt === undefined) row.planAt = f.data.planAt;
      break;
    case 'pending':
    case 'pending.gone': {
      const id = f.event === 'pending' ? f.data.pending.id : f.data.id;
      const list = [...view.pending];
      if (p.slot != null) {
        if (list[p.slot]?.id !== id) return 0;
        list.splice(p.slot, 1);
      }
      if (f.event === 'pending') list.push(f.data.pending);
      view.pending = list;
      break;
    }
    case 'prompt.suggestion':
      if (p.show) view.suggestion = { entryId: f.data.entryId, text: f.data.text };
      break;
    case 'queue':
      view.queue = f.data.queue;
      break;
    case 'commands':
      view.commands = f.data.commands;
      break;
    default:
      return 0;
  }
  return p.rev;
}

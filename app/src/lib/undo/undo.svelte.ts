// Round 9, lane undo: Undo This Turn from a thread (PROTOCOL-2.md, "Undo This Turn"). The engine takes the turn and
// everything after it out of the thread and out of what the agent remembers, keeps every message on an "(undone)"
// branch, puts the files back where their checkpoint was taken and the prompt into the draft. Here: what the turn
// is (key.svelte.ts), what the ask says will go and stay, the call, and the prompt handed to the open message box.
// Loaded with the ask.
import type { App } from '../state/app.svelte';
import type { Entry } from '../protocol/types';
import { EngineError } from '../protocol/types';
import { WUN } from '../words-undo';
import { WUA } from './words-ask';
import { handoff, startsTurn, type TurnStart } from './key.svelte';

/** What the ask lists: whether the files go back, and how many turns after this one go too. */
export function offer(entries: Entry[], prompt: TurnStart) {
  const i = entries.findIndex((e) => e.id === prompt.id);
  // r26-helpers (C6): a wake turn after it is a turn of its own too.
  const later = entries.slice(i + 1).filter(startsTurn).length;
  // A checkpoint taken before the thread moved to a worktree was taken in another checkout: the engine leaves the
  // files then, and the ask says so.
  const moved = entries.slice(i + 1).some((e) => e.type === 'notice' && e.notice === 'worktree-made');
  const files: 'restored' | 'none' | 'elsewhere' = !prompt.checkpoint ? 'none' : moved ? 'elsewhere' : 'restored';
  return { later, files };
}

export async function undoTurn(app: App, id: string, entryId: string) {
  try {
    const r = await app.engine.call('thread.undoTurn', { id, entryId });
    const v = app.detail?.id === id ? app.detail : null;
    if (v && r.restore) v.restores = [...v.restores.filter((x) => x.id !== r.restore!.id), r.restore].slice(-20);
    if (r.draft) handoff.draft = { id, text: r.draft };
    app.say(WUA.done(r.turns, r.files));
    return r;
  } catch (e) {
    if (e instanceof EngineError && e.code === 'conflict' && (app.shells.get(id)?.run === 'working' || app.shells.get(id)?.run === 'waiting')) app.warn(WUN.working);
    else app.fail(e);
    return null;
  }
}

// What an agent's usage comes to (POLISH.md 65), from the windows the engine sends (`Usage`). Nothing is invented: a
// window shows only where the agent reports it.
//
// For other screens (polish 22 in Settings' Agents, 33 in New thread): `tightest(usage)` is the one figure to put
// beside an agent, the window with the least left, and `leftOf(window)` its share left, 0 to 100.
import type { Usage, UsageWindow } from './protocol/types';

const KNOWN = new Set(['5h', 'week', 'month']);

/** A window's share left, 0 to 100, rounded. */
export const leftOf = (w: UsageWindow) => Math.max(0, Math.min(100, Math.round(100 - w.usedPct)));

/** The windows of one agent that this app knows how to name, in the engine's order (shortest first). */
export const windowsOf = (u: Usage | undefined): UsageWindow[] => (u?.readable ? u.windows.filter((w) => KNOWN.has(w.name)) : []);

/** r18-agyuse: windows in runs of one group each, in their order: an agent's own windows (`group` null) and each
 *  group of models that shares its limits (Antigravity's "Gemini Models"), with the models in it. */
export function byGroup<T>(items: T[], windowOf: (t: T) => UsageWindow): { group: string | null; models: string[]; items: T[] }[] {
  const out: { group: string | null; models: string[]; items: T[] }[] = [];
  for (const it of items) {
    const w = windowOf(it);
    const g = w.group ?? null;
    const last = out[out.length - 1];
    if (last && last.group === g) last.items.push(it);
    else out.push({ group: g, models: w.groupModels ?? [], items: [it] });
  }
  return out;
}

/** The agent's tightest limit: the window with the least left (the shorter window on a tie), or null where the engine
 *  has read no window for it. A model's own week counts: it is a limit the agent stops at. */
export function tightest(u: Usage | undefined): { window: UsageWindow; left: number } | null {
  let best: { window: UsageWindow; left: number } | null = null;
  for (const w of windowsOf(u)) {
    const left = leftOf(w);
    if (!best || left < best.left) best = { window: w, left };
  }
  return best;
}

/** What the usage card and the full view say of an agent: its limits; none read yet ("after its first run"); or none
 *  at all (it reports no limit). */
export type UsageKind = 'limits' | 'first-run' | 'none';
export function usageKind(u: Usage): UsageKind {
  if (windowsOf(u).length) return 'limits';
  // Read, and no window this app can name: as good as no limit.
  if (u.noLimits || u.readable || !['claude','codex','antigravity','opencode','fake'].includes(u.agentId.split('~')[0])) return 'none';
  return 'first-run';
}

/** r23-usage2 (Sam: "the ones that don't support it specifically the claude code api and Pi should be removed"): whether
 *  an agent has a place in Usage (the pop-up, the list's foot, the usage card). One this computer has (never the Demo
 *  agent unless it reported some) or one read; never one that reports no limit (an ACP agent, Pi) or whose figures
 *  name no window, nor an account on an API key with no limit read (what it spends is in Spending). */
export function inUsage(u: Usage, a: { installed: boolean; apiKey?: unknown } | undefined): boolean {
  if (!(u.readable || (u.agentId !== 'fake' && !!a?.installed))) return false;
  if (u.resetTickets?.count || windowsOf(u).length) return true;
  return usageKind(u) === 'first-run' && !a?.apiKey;
}

// A reported quota is useful even just after reset. Only hide subscriptions
// that have no readable meter or reset tickets yet.
export function hasUsage(u: Usage): boolean {
  return !!u.resetTickets?.count || windowsOf(u).length > 0;
}

/** Left or Used, a preference of this device (the full view writes it). */
export const SHOWN = 'lumen.usage.shown';
export function readShown(): 'left' | 'used' {
  try {
    return localStorage.getItem(SHOWN) === 'used' ? 'used' : 'left';
  } catch {
    return 'left';
  }
}

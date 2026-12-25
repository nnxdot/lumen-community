// Round 28 (lane folders, Sam's 105): her thread folders as lumen-engine keeps them with the settings
// (`threadFolders`, lumen-proto `thread_folders.rs`; the rules are folders/rules.ts). `?folders=demo` starts the
// browser's world with three folders of its own threads, for the pictures (mock/folders-demo.ts).
import type * as P from '../../protocol/types';
import { tidyFolders, withoutGone } from '../../folders/rules';
import ICONS from '../../../../tools/pixel-icons.json';

const names = new Set(Object.keys((ICONS as { map: Record<string, string> }).map));

/** `settings.set`'s `threadFolders` put into `next`, or the problem in words; a gone folder leaves her order. */
export function setFolders(next: P.Settings, given: unknown): string | null {
  const t = tidyFolders(given, (n) => names.has(n));
  if (typeof t === 'string') return t;
  if (t.length) next.threadFolders = t;
  else delete next.threadFolders;
  return null;
}
export function tidyOrders(next: P.Settings) {
  const o = next.listOrders;
  if (!o) return;
  const f = next.threadFolders ?? [];
  const inbox = withoutGone(o.inbox, f);
  const threads = withoutGone(o.threads, f);
  next.listOrders = { ...(inbox?.length ? { inbox } : {}), ...(threads?.length ? { threads } : {}) };
}

// Round 23 settings (index.html "keys", polish 20): the keys of the four groups as caps of this computer (⌘ on a Mac,
// Ctrl on a PC, ⇧ and ↵ on a Mac, Shift and Enter elsewhere), and a search over them by action or by key.
import type { Os } from '../../platform';
import { capWord } from '../../ui/keycap';
import { KEY_GROUPS } from './words-r9';
import { WRS } from './words-r23s-rest';

export type KeyRow = { alts: string[][]; what: string };
export type KeyGroup = { id: string; icon: string; rows: KeyRow[] };

/** One written key ("mod K", "Shift", "Ctrl `") as the caps it is pressed with on this computer. */
function caps(os: Os, k: string): string[] {
  if (k.startsWith('mod ')) return [os === 'mac' ? '⌘' : 'Ctrl', capWord(os, k.slice(4))];
  if (k === 'Ctrl `') return ['Ctrl', '`'];
  return [capWord(os, k)];
}

/** The four groups for this computer. "@" says what it names now: a file, a model or a project. */
export function keyGroups(os: Os): KeyGroup[] {
  return KEY_GROUPS.map((g) => ({
    id: g.id,
    icon: g.icon,
    rows: g.rows.map(([alts, what]) => ({
      alts: alts.map((ks) => ks.flatMap((k) => caps(os, k))),
      what: alts.length === 1 && alts[0].length === 1 && alts[0][0] === '@' ? WRS.mention : what,
    })),
  }));
}

/** What was typed, and a row's caps, in one form: the modifier is "mod" whatever it is called, no spaces or "+". */
const norm = (s: string) =>
  s
    .toLowerCase()
    .replace(/⌘|\bcmd\b|\bcommand\b|\bctrl\b|\bcontrol\b/g, 'mod')
    .replace(/⇧/g, 'shift')
    .replace(/↵|\breturn\b/g, 'enter')
    .replace(/[\s+]+/g, '');

/** The groups with only the rows that match `q` (its action's words, or its keys); groups left empty go. */
export function findKeys(groups: KeyGroup[], q: string): KeyGroup[] {
  const t = q.trim().toLowerCase();
  if (!t) return groups;
  const words = t.split(/\s+/);
  const keys = norm(t);
  return groups
    .map((g) => ({
      ...g,
      rows: g.rows.filter((r) => words.every((w) => r.what.toLowerCase().includes(w)) || r.alts.some((a) => norm(a.join(' ')) === keys || (keys.length > 1 && norm(a.join(' ')).includes(keys)))),
    }))
    .filter((g) => g.rows.length);
}

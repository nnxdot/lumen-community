// r23-dictionary: her own list as Settings changes it, checked here as the engine checks it (settings.rs
// `dictionary`) so a word that would be refused is said at once. The list is kept on the computer, in its settings,
// and sent with them to every device connected to it; a change is the whole list given back (`settings.set`
// `dictionary`).
import type { DictWord } from '../../protocol/types';

export const DICT_MAX = 300;
export const DICT_TEXT_MAX = 60;
export const DICT_SOUNDS_MAX = 5;

export type Refused = 'empty' | 'full' | 'long' | 'many' | 'there';

const tidy = (s: string) => s.trim().split(/\s+/).join(' ');

/** "co-decks, code x" as its sounds: each once, never the word itself. */
export function soundsOf(text: string, word: string): string[] {
  const out: string[] = [];
  for (const s of text.split(',').map(tidy).filter(Boolean))
    if (s.toLowerCase() !== word.toLowerCase() && !out.some((o) => o.toLowerCase() === s.toLowerCase())) out.push(s);
  return out;
}

/** The list with `word` added, or put in place of the word at `at`; or why not. */
export function putWord(list: DictWord[], word: string, sounds: string, at?: number): { list: DictWord[] } | { refused: Refused } {
  if (/\p{Cc}/u.test(word.trim()) || sounds.split(',').some((x) => /\p{Cc}/u.test(x.trim()))) return { refused: 'long' };
  const w = tidy(word);
  if (!w) return { refused: 'empty' };
  const s = soundsOf(sounds, w);
  if ([w, ...s].some((x) => [...x].length > DICT_TEXT_MAX || /\p{Cc}/u.test(x))) return { refused: 'long' };
  if (s.length > DICT_SOUNDS_MAX) return { refused: 'many' };
  if (list.some((o, i) => i !== at && o.word.toLowerCase() === w.toLowerCase())) return { refused: 'there' };
  const entry: DictWord = s.length ? { word: w, sounds: s } : { word: w };
  if (at !== undefined && at >= 0 && at < list.length) return { list: list.map((o, i) => (i === at ? entry : o)) };
  if (list.length >= DICT_MAX) return { refused: 'full' };
  return { list: [...list, entry] };
}

export function dropWord(list: DictWord[], at: number): DictWord[] {
  return list.filter((_, i) => i !== at);
}

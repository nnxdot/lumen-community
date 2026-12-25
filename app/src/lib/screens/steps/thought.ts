// r18-stream: a thought's row is one short line (Sam: "messages of 'thought this' in threads are super long and just
// cut off half the time"). It says how long the agent thought ("Thought for 12s"), or the agent's own short title for
// the thought where it gives one (Codex's reasoning summaries begin with a bold line, "**Planning the fix**"), cut at
// a word, never mid-word. The whole thinking opens under it, in paragraphs, a bold title line drawn bold.
import type { Step } from '../../protocol/types';
import { duration } from '../../time';

export const WTH = {
  thinking: 'Thinking',
  thoughtFor: (t: string) => `Thought for ${t}`,
  /** Under a second, or a time the agent didn't give. */
  thoughtBriefly: 'Thought briefly',
};

/** The most characters of a title on the row: one line on a 360 px phone beside its icon and time. */
export const TITLE_MAX = 40;

/** A title line: `**words**` alone on its line, or a Markdown heading. */
const TITLE = /^(?:\*\*([^*\n]{2,}?)\*\*|#{1,6}\s+(.{2,}?))\s*:?\s*$/;

/** The whole thinking (the engine keeps it in `answer`; older steps only have their one-line detail). */
export const thinkingOf = (s: Step) => s.answer?.trim() || s.detail?.trim() || '';

/** Words cut at a word to at most `max` characters, with an ellipsis where something was cut. */
export function atWord(t: string, max = TITLE_MAX): string {
  const w = t.replace(/\s+/g, ' ').trim();
  if (w.length <= max) return w;
  const cut = w.slice(0, max - 1);
  const sp = cut.lastIndexOf(' ');
  return (sp >= max / 2 ? cut.slice(0, sp) : cut).replace(/[\s,.;:–—-]+$/, '') + '…';
}

/** The agent's own title for a thought: its first line, where that line is a title. */
export function thoughtTitle(text: string): string {
  const first = text.split('\n').find((l) => l.trim())?.trim() ?? '';
  const m = TITLE.exec(first);
  const t = (m?.[1] ?? m?.[2] ?? '').trim();
  return t ? atWord(t) : '';
}

/** A thought row's words: its title, else how long it took. `timed` when the words already carry the time. */
export function thoughtLine(s: Step): { verb: string; timed: boolean } {
  if (s.state === 'running') {
    // Prism emits public tool preparation status separately from thought text.
    return { verb: s.title ? atWord(s.title) : WTH.thinking, timed: false };
  }
  const title = thoughtTitle(thinkingOf(s));
  if (title) return { verb: title, timed: false };
  const ms = s.ms;
  return ms !== undefined && ms >= 1000 ? { verb: WTH.thoughtFor(duration(ms).replace(/\.\ds$/, 's')), timed: true } : { verb: WTH.thoughtBriefly, timed: true };
}

/** The opened thought: its paragraphs, a title line marked to be drawn bold. */
export function thoughtParas(text: string): { v: string; title: boolean }[] {
  return text
    .split(/\n[ \t]*\n/)
    .map((p) => p.replace(/^\n+|\s+$/g, ''))
    .filter((p) => p.trim())
    .map((p) => {
      const m = TITLE.exec(p.trim());
      return m ? { v: (m[1] ?? m[2]).trim(), title: true } : { v: p, title: false };
    });
}

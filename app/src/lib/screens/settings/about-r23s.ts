// Round 23 settings (polish 22): About opens on what's new: three lines of what this build brought, from the update
// feed's notes where the app has them (the notes of the update that brought this build), else What's New's own list.

/** At most three lines: the notes' own lines (a list's "-", "*" or "•" taken off), else the fallback's first three. */
export function buildLines(notes: string | undefined, fallback: string[]): string[] {
  const own = (notes ?? '')
    .split('\n')
    .map((l) => l.replace(/^\s*(?:[-*•]|\d+[.)])\s+/, '').trim())
    .filter((l) => l && !/^#+\s/.test(l));
  return (own.length ? own : fallback).slice(0, 3);
}

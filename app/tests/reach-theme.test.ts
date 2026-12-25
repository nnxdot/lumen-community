// r22-reach (docs/REACH.md; BUILD-COMMON "Themes cover every new screen"): the request (R1), the started agent's card (C)
// and the settings (S) take every colour from the theme's tokens: no hex, rgb(), hsl() or named colour in the files
// this lane added or changed, in their styles, inline styles or code.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

const LIB = join(__dirname, '..', 'src', 'lib');
const FILES = [
  'screens/thread/ReachBlock.svelte',
  'screens/thread/ReachCards.svelte',
  'screens/thread/reach.css',
  'screens/thread/ReqBlock.svelte',
  'screens/thread/ReqRecord.svelte',
  'screens/thread/AllowMenu.svelte',
  'screens/steps/subagents.ts',
  'tools/ReachPart.svelte',
  'tools/reach-part.css',
  'tools/BotLumen.svelte',
  'tools/ToolsPart.svelte',
  'tools/words-reach-computers.ts',
];
// Named colours a stylesheet could use (CSS Color 4's common ones; `transparent` and `currentColor` are no colour).
const NAMED = ['black', 'white', 'red', 'green', 'blue', 'orange', 'yellow', 'purple', 'grey', 'gray', 'silver', 'teal', 'navy', 'maroon', 'olive', 'lime', 'aqua', 'fuchsia', 'pink', 'brown', 'gold', 'crimson', 'tomato', 'coral', 'salmon', 'indigo', 'violet'];

/** The colour literals in a file's styles and code, with their lines. */
export function literals(text: string): string[] {
  const out: string[] = [];
  text.split('\n').forEach((line, i) => {
    // Comments say what colour a thing is; only what is drawn counts.
    const l = line.replace(/\/\/.*$/, '').replace(/\/\*.*?\*\//g, '').replace(/<!--.*?-->/g, '');
    const hex = l.match(/(?<![\w&-])#[0-9a-fA-F]{3,8}\b/g);
    const fn = l.match(/\b(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch)\(/g);
    // A token's name (var(--color-green)) is not a colour written in.
    const bare = l.replace(/var\(--[\w-]+/g, 'var(');
    const named = NAMED.filter((n) => new RegExp(`(?:color|background|border(?:-[a-z]+)?|fill|stroke|outline|box-shadow)\\s*:[^;]*\\b${n}\\b`).test(bare));
    for (const x of [...(hex ?? []), ...(fn ?? []), ...named]) out.push(`${i + 1}: ${x}`);
  });
  return out;
}

describe('reach screens follow the theme', () => {
  it('finds a literal where there is one', () => {
    expect(literals('.x { color: #fff; }')).toHaveLength(1);
    expect(literals('.x { background: rgb(1, 2, 3); }')).toHaveLength(1);
    expect(literals('.x { border-color: white; }')).toHaveLength(1);
    expect(literals('.x { color: var(--color-tx); background: transparent; }')).toHaveLength(0);
    expect(literals('.x { color: var(--color-green); }')).toHaveLength(0);
  });
  for (const f of FILES) {
    it(`${f} has no colour literal`, () => {
      expect(literals(readFileSync(join(LIB, f), 'utf8'))).toEqual([]);
    });
  }
  it('its corners come from the radius tokens', () => {
    for (const f of ['screens/thread/reach.css', 'tools/reach-part.css']) {
      const css = readFileSync(join(LIB, f), 'utf8');
      for (const m of css.matchAll(/border-radius:\s*([^;]+);/g)) expect(m[1], f).toMatch(/var\(--radius-|calc\(.*--radius-scale/);
    }
  });
});

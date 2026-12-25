// R22, lane agentsview (Sam: "make sure themes automatically cover every new screen / section on both pc / phone"):
// the screens this lane added or changed take every colour from the theme's tokens. No hex, rgb(), hsl() or named
// colour in their CSS, markup or TS; corners from the radius tokens (or a circle).
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';

const LIB = path.join(__dirname, '../src/lib');
const FILES = [
  'agents-there/agentsview.css',
  'agents-there/AgentLine.svelte',
  'agents-there/AgentPage.svelte',
  'agents-there/MachineChooser.svelte',
  'agents-there/UpdateKey.svelte',
  'agents-there/UpdatesList.svelte',
  'agents-there/UpdatesRow.svelte',
  'agents-there/rules.ts',
  'agents-there/store.svelte.ts',
  'agents-there/on.ts',
  'agents-there/words-agentsview.ts',
  'screens/settings/Agents.svelte',
];
const NAMED = ['white', 'black', 'red', 'green', 'blue', 'gray', 'grey', 'orange', 'purple', 'yellow', 'teal', 'navy', 'silver', 'pink', 'brown'];
/** The colour literals in a file's text (comments taken out first). */
function literals(text: string): string[] {
  const t = text.replace(/\/\*[\s\S]*?\*\//g, '').replace(/<!--[\s\S]*?-->/g, '').replace(/^\s*\/\/.*$/gm, '');
  const out = [...t.matchAll(/#[0-9a-fA-F]{3,8}\b(?![\w-])/g), ...t.matchAll(/\b(rgba?|hsla?|hwb|lab|lch|oklch|oklab)\(/g)].map((m) => m[0]);
  // A named colour as a CSS value: after a colour property's colon.
  for (const m of t.matchAll(/(?:^|[;{\s])(?:color|background|background-color|border(?:-[a-z]+)?|outline|box-shadow|fill|stroke)\s*:\s*([^;}]+)/g)) {
    for (const w of NAMED) if (new RegExp(`(^|[\\s,(])${w}($|[\\s,)])`).test(m[1])) out.push(w);
  }
  return out;
}

describe('the agents view and the update key follow the theme', () => {
  for (const f of FILES) {
    it(`${f} has no colour literal`, () => {
      expect(literals(fs.readFileSync(path.join(LIB, f), 'utf8'))).toEqual([]);
    });
  }
  it('its corners come from the radius tokens', () => {
    const css = fs.readFileSync(path.join(LIB, 'agents-there/agentsview.css'), 'utf8');
    const radii = [...css.matchAll(/border-radius:\s*([^;]+);/g)].map((m) => m[1].trim());
    expect(radii.filter((r) => !/^var\(--radius-\d+\)$/.test(r) && r !== '50%' && r !== '0')).toEqual([]);
  });
  it('the scan finds what it looks for', () => {
    expect(literals('a { color: #fff; background: rgb(0 0 0); border: 1px solid red }')).toEqual(['#fff', 'rgb(', 'red']);
    expect(literals('a { color: var(--color-tx) } /* #fff */')).toEqual([]);
  });
});

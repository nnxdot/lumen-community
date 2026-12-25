// Round 22 (lane newproject; Sam: themes cover every new screen): the files this lane added or changed carry no colour
// of their own: no hex, rgb(), hsl(), oklch() or named colour, only the theme's tokens (docs/THEMES.md).
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';

const ROOT = path.join(__dirname, '../src/lib');
const FILES = [
  'newthread/new-project.ts',
  'screens/compose/NewThreadPane.svelte',
  'phone/NewPickers.svelte',
  'projects/NewProject.svelte',
  'projects/ProjectsSheets.svelte',
  'projects/open.svelte.ts',
  'devices/AddThere.svelte',
  'words-newthread.ts',
];
const NAMED = 'white|black|red|green|blue|yellow|orange|purple|gray|grey|silver|navy|teal|maroon|olive|lime|aqua|fuchsia|pink|brown|gold';
const LITERALS = [
  /#[0-9a-fA-F]{3,8}\b(?![\w-])/,
  /\b(?:rgba?|hsla?|oklch|oklab|lab|lch|hwb)\(/,
  new RegExp(`(?:color|background(?:-color)?|border(?:-[a-z]+)?|fill|stroke|outline(?:-color)?)\\s*:\\s*[^;]*\\b(?:${NAMED})\\b`, 'i'),
];
// Code comments and words for people are not colours: only code and styles are read.
const strip = (s: string) => s.replace(/\/\*[\s\S]*?\*\//g, '').replace(/<!--[\s\S]*?-->/g, '').replace(/(^|[^:])\/\/.*$/gm, '$1');

describe('no colour literal in the files New project… touched', () => {
  for (const f of FILES)
    it(f, () => {
      const lines = strip(fs.readFileSync(path.join(ROOT, f), 'utf8')).split('\n');
      const bad = lines.map((l, i) => [i + 1, l] as const).filter(([, l]) => LITERALS.some((r) => r.test(l)));
      expect(bad.map(([n, l]) => `${f}:${n}: ${l.trim()}`)).toEqual([]);
    });
});

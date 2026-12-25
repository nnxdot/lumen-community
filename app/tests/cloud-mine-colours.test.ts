// Round 22, lane cloudexisting (THEMES.md, "Themes cover every new screen"): the files this lane added or changed for
// her own machines take every colour from the theme's tokens: no hex, rgb(), hsl() or named colour.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const LIB = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../src/lib/cloud');
const FILES = ['MineSheet.svelte', 'CloudPart.svelte', 'cloud.css', 'words-cloud.ts'];
const NAMED = /\b(?:color|background|border(?:-[a-z]+)?|fill|stroke|outline)\s*:\s*[^;]*\b(?:white|black|red|green|blue|gray|grey|orange|yellow|purple|pink|silver|navy|teal)\b/i;

function literals(text: string): string[] {
  const out: string[] = [];
  for (const [i, line] of text.split('\n').entries()) {
    // Comments and the theme's own variables (`var(--color-red)`) aside.
    const code = line.replace(/\/\/.*$/, '').replace(/\/\*.*?\*\//g, '').replace(/var\(--[\w-]+[^)]*\)/g, 'var()');
    if (/#[0-9a-fA-F]{3,8}\b(?![\w-])/.test(code) && /[:=(\s]#[0-9a-fA-F]{3,8}\b/.test(code)) out.push(`${i + 1}: ${line.trim()}`);
    else if (/\b(?:rgba?|hsla?|oklch|lab|lch)\(/i.test(code)) out.push(`${i + 1}: ${line.trim()}`);
    else if (NAMED.test(code)) out.push(`${i + 1}: ${line.trim()}`);
  }
  return out;
}

describe('her own machines take their colours from the theme', () => {
  for (const f of FILES)
    it(f, () => {
      expect(literals(fs.readFileSync(path.join(LIB, f), 'utf8'))).toEqual([]);
    });
  it('the scan finds a literal when there is one', () => {
    expect(literals('.x { color: #fff; }\n.y { background: rgb(0 0 0); }\n.z { border-color: red; }')).toHaveLength(3);
    expect(literals('.x { color: var(--color-red); }')).toEqual([]);
  });
});

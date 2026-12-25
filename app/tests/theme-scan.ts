// Round 23, lane themes (Sam, 2026-12-04: "make sure themes adapt to all our changes today … none existing break and no
// new ones break themselves"): the scans tests/theme-guards.test.ts runs over every file under src/lib, so a screen any
// lane adds later is held to THEMES.md by itself, with no list of files to keep up to date.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const APP = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
export const LIB = path.join(APP, 'src/lib');

/** Every .svelte, .css and .ts file under src/lib, as paths relative to it. */
export function libFiles(): string[] {
  const out: string[] = [];
  const walk = (dir: string) => {
    for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
      const p = path.join(dir, e.name);
      if (e.isDirectory()) walk(p);
      else if (/\.(svelte|css|ts)$/.test(e.name) && !e.name.endsWith('.d.ts')) out.push(path.relative(LIB, p).split(path.sep).join('/'));
    }
  };
  walk(LIB);
  return out.sort();
}

/** A file's text with its comments blanked (lines kept, so a finding's line is the file's). Words for people are not
 *  colours either, but they live in words files that hold no CSS: those are read like any other code. */
export function stripComments(text: string): string {
  const blank = (m: string) => m.replace(/[^\n]/g, ' ');
  return text
    .replace(/\/\*[\s\S]*?\*\//g, blank)
    .replace(/<!--[\s\S]*?-->/g, blank)
    .replace(/(^|[^:'"`\w\\])\/\/[^\n]*/g, (m, pre: string) => pre + blank(m.slice(pre.length)));
}

/** CSS's named colours a stylesheet might reach for (CSS Color 4's common ones). `transparent` and `currentColor` are
 *  no colour of their own. */
const NAMED = ['white', 'black', 'red', 'green', 'blue', 'gray', 'grey', 'orange', 'purple', 'yellow', 'teal', 'navy', 'silver', 'pink', 'brown', 'maroon', 'olive', 'lime', 'aqua', 'fuchsia', 'gold', 'crimson', 'tomato', 'coral', 'salmon', 'indigo', 'violet', 'beige', 'ivory', 'khaki', 'tan', 'cyan', 'magenta'];
const COLOUR_PROP = /(?:^|[;{\s"'`])(?:color|background(?:-color)?|border(?:-(?:top|right|bottom|left))?(?:-color)?|outline(?:-color)?|fill|stroke|box-shadow|text-shadow|caret-color|accent-color|text-decoration(?:-color)?|column-rule(?:-color)?)\s*:\s*([^;}"'`]+)/gi;

export type Literal = { line: number; text: string; what: string; prop: string | null };

/** Every colour written into a file: hex, a colour function with fixed numbers, or a named colour as a colour
 *  property's value. `prop` is the custom property it defines when it sits in one (`--color-acc: #0f6b5f`), which is
 *  where a token is defined rather than used. A colour function built from a value read at run time (`rgb(${…})`,
 *  `rgb(var(--…) / .4)`) is not one, nor is a mask's opaque ink (`linear-gradient(#000 0 0)`, a mask reads only alpha). */
export function literals(text: string): Literal[] {
  const out: Literal[] = [];
  const lines = stripComments(text).split('\n');
  let inMask = false;
  lines.forEach((raw, i) => {
    // A declaration that runs over several lines: a mask's layers stay a mask until its `;`.
    const startsMask = /(?:^|[\s;{])(?:-webkit-)?mask(?:-image)?\s*:/.test(raw);
    const mask = inMask || startsMask;
    if (startsMask) inMask = true;
    if (inMask && /;/.test(raw)) inMask = false;
    const prop = raw.match(/^\s*(--[\w-]+)\s*:/)?.[1] ?? null;
    const line = raw.replace(/var\(--[\w-]+/g, 'var(');
    const found: string[] = [];
    for (const m of line.matchAll(/(?<![\w&$-])#([0-9a-fA-F]{3,8})(?![\w-])/g)) {
      if (![3, 4, 6, 8].includes(m[1].length)) continue;
      if (mask && /^0{3,4}$|^000000(ff)?$/i.test(m[1])) continue;
      found.push(m[0]);
    }
    for (const m of line.matchAll(/\b(rgba?|hsla?|hwb|lab|lch|oklab|oklch)\(\s*([^)]*)/g)) {
      if (/^\$\{|^var\(|^\$|^`/.test(m[2].trim())) continue;
      // Words that happen to end in "lab(" or "lch(": a call in code, not a colour.
      if (!/^[\d.\s,%/+-]*(?:deg|turn|none)?[\d.\s,%/+-]*$/.test(m[2].split(')')[0])) continue;
      found.push(`${m[1]}(${m[2].split(')')[0]})`);
    }
    for (const m of line.matchAll(COLOUR_PROP)) {
      for (const w of NAMED) if (new RegExp(`(?:^|[\\s,(])${w}(?:$|[\\s,)!])`, 'i').test(m[1])) found.push(w);
    }
    for (const f of found) out.push({ line: i + 1, text: raw.trim().slice(0, 140), what: f, prop });
  });
  return out;
}

/** The `border-radius` values a stylesheet writes in pixels (not a radius token, not 0, not a circle). */
export function pixelRadii(text: string): { line: number; value: string }[] {
  const out: { line: number; value: string }[] = [];
  stripComments(text)
    .split('\n')
    .forEach((l, i) => {
      for (const m of l.matchAll(/border(?:-(?:top|bottom)-(?:left|right))?-radius\s*:\s*([^;}"]+)/g)) {
        const v = m[1].replace(/!important/, '').trim();
        if (/\d(?:\.\d+)?px/.test(v.replace(/calc\([^)]*var\(--radius-scale[^)]*\)\)?/g, '').replace(/var\([^)]*\)/g, ''))) out.push({ line: i + 1, value: v });
      }
    });
  return out;
}

/** The font families a file names other than through the theme's font variables. */
export function fontFamilies(text: string): { line: number; value: string }[] {
  const out: { line: number; value: string }[] = [];
  stripComments(text)
    .split('\n')
    .forEach((l, i) => {
      for (const m of l.matchAll(/font-family\s*:\s*([^;}"]+)/g)) {
        const v = m[1].replace(/!important/, '').trim();
        if (/^(?:inherit|var\(--font-(?:body|mono|title|sans)(?:,[^)]*)?\)|monospace|ui-monospace)$/.test(v)) continue;
        out.push({ line: i + 1, value: v });
      }
      for (const m of l.matchAll(/font:\s*[^;}"]*?\b(\d+px(?:\/[\d.]+)?)\s+([^;}"]+)/g)) {
        const v = m[2].trim();
        if (/^(?:inherit|var\(--font-(?:body|mono|title|sans)[^)]*\))/.test(v)) continue;
        out.push({ line: i + 1, value: `font: … ${v}` });
      }
    });
  return out;
}

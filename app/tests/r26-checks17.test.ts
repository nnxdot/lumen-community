// Round 26, the checks before build 17 (lumen-next-lanes/r26/CHECKS17.md): what the merges put together. Lane thread's
// line above the message box (screens/thread/NextLine.svelte, mounted first inside Composer.svelte) sits inside the
// beam's host (ThreadPane's and PThread's <Beam>), which went round its first element: the working beam went round the
// amber line, not the box, and on a computer the line ran wider than the box (640 px in the middle of the pane).
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';

const src = (f: string) => fs.readFileSync(new URL(`../src/lib/${f}`, import.meta.url), 'utf8');

describe('the next thread line and the beam (round 26 merges)', () => {
  it('the beam goes round the first element not marked data-beam-skip, and the line is so marked', () => {
    expect(src('ui/Beam.svelte')).toMatch(/!e\.hasAttribute\('data-beam-skip'\)/);
    expect(src('ui/Beam.svelte')).not.toMatch(/host\?\.firstElementChild/);
    expect(src('screens/thread/NextLine.svelte')).toMatch(/<button class="nxl k" data-beam-skip/);
    expect(src('screens/Composer.svelte')).toMatch(/<NextLine \{id\} \/>/);
  });
  it("on a computer the line is the box's width, 640 px in the middle", () => {
    expect(src('styles/inbox.css')).toMatch(/\.comp \{\n {2}max-width: 640px;\n {2}margin: 0 auto;/);
    expect(src('screens/thread/NextLine.svelte')).toMatch(/:global\(\.cwrap\) \.nxl \{\n {4}max-width: 640px;\n {4}margin: 0 auto 8px;/);
  });
});

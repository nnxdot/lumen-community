// Round 13, lane phone (docs/reports/R13-PHONE.md): a foldable's fold as the shell reports it (posture.svelte.ts), and
// Back closing the last sheet raised before anything else (back-stack.svelte.ts, app.back and app.depth).
import { describe, expect, it } from 'vitest';
import { flushSync } from 'svelte';
import { foldOfSegments, kindOf, readFold, splitAt, type Fold } from '../src/lib/phone/posture.svelte';
import { backHeld, backToHeld, holdBack } from '../src/lib/phone/back-stack.svelte';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { App } from '../src/lib/state/app.svelte';

const fold = (o: Partial<Fold>): Fold => ({ state: 'half', orientation: 'vertical', separating: true, left: 442, top: 0, right: 442, bottom: 1104, ...o });

describe('posture', () => {
  it('reads book mode, tabletop and flat as Android reports them', () => {
    expect(kindOf(null)).toBe('flat');
    expect(kindOf(fold({}))).toBe('book');
    expect(kindOf(fold({ orientation: 'horizontal' }))).toBe('table');
    expect(kindOf(fold({ state: 'flat', separating: false }))).toBe('flat');
    // A dual screen's hinge separates even laid flat.
    expect(kindOf(fold({ state: 'flat', separating: true }))).toBe('book');
  });
  it('splits the Fold on its fold: the 20 px seam centred on a line, the hinge itself where it is wider', () => {
    expect(splitAt(fold({}), 884)).toEqual({ left: 432, seam: 20 });
    expect(splitAt(fold({ left: 470, right: 500 }), 884)).toEqual({ left: 470, seam: 30 });
    expect(splitAt(fold({ state: 'flat', separating: false }), 884)).toEqual({ left: 432, seam: 20 });
    // Across the screen, or so near an edge that a page could not fit: the middle, as before.
    expect(splitAt(fold({ orientation: 'horizontal' }), 884)).toBeNull();
    expect(splitAt(fold({ left: 120, right: 120 }), 884)).toBeNull();
    expect(splitAt(null, 884)).toBeNull();
  });
  it('takes only a well-formed fold from the shell', () => {
    expect(readFold({ state: 'half', orientation: 'vertical', separating: true, left: 442, top: 0, right: 442, bottom: 1104 })).toEqual(fold({}));
    expect(readFold(null)).toBeNull();
    expect(readFold('null')).toBeNull();
    expect(readFold({ state: 'half', left: 'x', top: 0, right: 1, bottom: 1 })).toBeNull();
    expect(readFold({ state: 'half', left: 500, top: 0, right: 400, bottom: 1 })).toBeNull();
  });
  it("reads the browser's two viewport segments as the fold between them", () => {
    expect(foldOfSegments([{ left: 0, top: 0, right: 442, bottom: 1104 }, { left: 442, top: 0, right: 884, bottom: 1104 }])).toEqual(fold({}));
    expect(foldOfSegments([{ left: 0, top: 0, right: 884, bottom: 540 }, { left: 0, top: 564, right: 884, bottom: 1104 }])).toMatchObject({ orientation: 'horizontal', top: 540, bottom: 564 });
    expect(foldOfSegments([{ left: 0, top: 0, right: 884, bottom: 1104 }])).toBeNull();
    expect(foldOfSegments(undefined)).toBeNull();
  });
});

describe('Back and the sheets', () => {
  it('closes the last sheet held first, then the one under it, each a step of the history', () => {
    const shut: string[] = [];
    const a = holdBack(() => shut.push('a'));
    const b = holdBack(() => shut.push('b'));
    expect(backHeld.n).toBe(2);
    expect(backToHeld()).toBe(true);
    expect(shut).toEqual(['b']);
    // The sheet lets go as it leaves; a release twice does nothing.
    b();
    b();
    expect(backHeld.n).toBe(1);
    a();
    expect(backHeld.n).toBe(0);
    expect(backToHeld()).toBe(false);
  });
  it("the app's Back closes a held sheet before the page under it, and depth counts it", async () => {
    const app = new App(new MockEngine(world('demo')), new URLSearchParams(), { client: false });
    await app.connect();
    app.setLayout('phone');
    app.pushPage('t-paged', 'thread');
    flushSync();
    const before = app.depth;
    const pages = app.pstack.length;
    let open = true;
    const release = holdBack(() => {
      open = false;
      release();
    });
    expect(app.depth).toBe(before + 1);
    app.back();
    expect(open).toBe(false);
    expect(app.pstack.length).toBe(pages);
    expect(app.depth).toBe(before);
    app.back();
    expect(app.pstack.length).toBe(pages - 1);
    app.dispose();
  });
});

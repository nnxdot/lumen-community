// Round 23 settings, lane fix2: the live check's two false refusals the themecheck lane found (R23S-THEMECHECK.md,
// "Breaks found" 1 and 2). A key a roomier theme moves below a scrolling pane's edge is reached by scrolling, not cut;
// a key that the pointer showed or hid between the two looks is the pointer's doing, not the theme's.
import { describe, expect, it } from 'vitest';
import { computedColour, drawnOver, liveProblems, visibleShare, type Around, type Keys } from '../src/lib/theme/live-check';

const box = (left: number, top: number, right: number, bottom: number) => ({ left, top, right, bottom });

describe('visibleShare', () => {
  // Settings on a computer: the pane scrolls (`.db.sett`, overflow auto) inside the dialog, which clips (`.sdlg`).
  const pane: Around = { overflowX: 'hidden', overflowY: 'auto', rect: box(200, 80, 1000, 718) };
  const dialog: Around = { overflowX: 'clip', overflowY: 'clip', rect: box(180, 60, 1020, 718) };

  it('a key across the bottom of a scrolling pane is not cut by the box that clips the pane', () => {
    // "Back up now" under stress-layer: 696 to 730, the pane and the dialog end at 718.
    expect(visibleShare(box(300, 696, 400, 730), [pane, dialog], 1200)).toBe(1);
    // Under Next it sat inside: whole either way.
    expect(visibleShare(box(300, 621, 400, 655), [pane, dialog], 1200)).toBe(1);
  });

  it('a box that clips on the other axis still cuts on that axis', () => {
    // The pane hides what runs past its sides: a key half past its right edge is half seen.
    expect(visibleShare(box(950, 300, 1050, 330), [pane, dialog], 1200)).toBeCloseTo(0.5, 5);
  });

  it('a clipping box inside the scrolling one still cuts', () => {
    // A card that clips (overflow hidden) inside the pane: what runs past the card's bottom is cut by the card.
    const card: Around = { overflowX: 'hidden', overflowY: 'hidden', rect: box(220, 100, 980, 400) };
    expect(visibleShare(box(300, 380, 400, 420), [card, pane, dialog], 1200)).toBeCloseTo(0.5, 5);
  });

  it('without a scrolling box, the clipping boxes and the window width cut as before', () => {
    const page: Around = { overflowX: 'hidden', overflowY: 'hidden', rect: box(0, 0, 390, 844) };
    // The phone's page (`.ph`, overflow hidden) with no scrolling pane between: a key across its bottom is cut.
    expect(visibleShare(box(20, 824, 120, 864), [page], 390)).toBeCloseTo(0.5, 5);
    // Past the window's right edge.
    expect(visibleShare(box(370, 100, 410, 140), [], 390)).toBeCloseTo(0.5, 5);
    // A row that scrolls sideways: past the window's edge is reached by scrolling.
    const row: Around = { overflowX: 'auto', overflowY: 'hidden', rect: box(0, 90, 390, 150) };
    expect(visibleShare(box(370, 100, 410, 140), [row], 390)).toBe(1);
  });

  it('the phone: a key below the scrolling detail inside the page that clips', () => {
    const pdet: Around = { overflowX: 'hidden', overflowY: 'auto', rect: box(0, 56, 390, 780) };
    const ph: Around = { overflowX: 'hidden', overflowY: 'hidden', rect: box(0, 0, 390, 844) };
    expect(visibleShare(box(20, 760, 370, 800), [pdet, ph], 390)).toBe(1);
  });

  it('a key with no size is not seen', () => {
    expect(visibleShare(box(10, 10, 10, 40), [], 390)).toBe(0);
  });
});

describe('liveProblems and hover', () => {
  const key = (over: Partial<Keys extends Map<Element, infer K> ? K : never> = {}) => ({
    name: 'Edit and send again',
    w: 28,
    h: 26,
    shown: true,
    cut: false,
    frac: 1,
    covered: false,
    ratio: 7,
    hover: 6,
    ...over,
  });
  const el = { isConnected: true, closest: () => null } as unknown as Element;

  // The pane around a key is hovered as well as the message that shows it: 8 boxes under the pointer with the message,
  // 6 with the pane alone.
  it('a key the pointer showed before and hid after refuses nothing', () => {
    const before: Keys = new Map([[el, key({ hover: 8 })]]);
    const after: Keys = new Map([[el, key({ hover: 6, shown: false })]]);
    expect(liveProblems(before, after)).toEqual([]);
  });

  it('a key the pointer came onto between the looks refuses nothing', () => {
    const before: Keys = new Map([[el, key({ hover: 6, ratio: 7 })]]);
    const after: Keys = new Map([[el, key({ hover: 8, ratio: 2 })]]);
    expect(liveProblems(before, after)).toEqual([]);
  });

  it('with the pointer where it was, a key the theme hid still refuses it', () => {
    const before: Keys = new Map([[el, key({ hover: 8 })]]);
    const after: Keys = new Map([[el, key({ hover: 8, shown: false, w: 0, h: 0 })]]);
    expect(liveProblems(before, after)).toEqual(['The key “Edit and send again” is hidden: it was 28 by 26 px and is 0 by 0, not drawn now.']);
    const b2: Keys = new Map([[el, key()]]);
    const a2: Keys = new Map([[el, key({ ratio: 3 })]]);
    expect(liveProblems(b2, a2)).toEqual(['The key “Edit and send again” reads at 3.00:1; text needs 4.5:1.']);
  });

  it('a key cut by a clipping box after the theme still refuses it', () => {
    const before: Keys = new Map([[el, key()]]);
    const after: Keys = new Map([[el, key({ frac: 0.6 })]]);
    expect(liveProblems(before, after)).toEqual(['The key “Edit and send again” is cut: 40% of it is outside the box it sits in now.']);
  });
});

describe('drawnOver: an open menu and what holds it are looked through', () => {
  // A stand-in for the page's elements: each knows its parent and whether it is a float (matches PASSING).
  class E {
    constructor(public name: string, public parent: E | null = null, public float = false) {}
    contains(o: E): boolean {
      for (let x: E | null = o; x; x = x.parent) if (x === this) return true;
      return false;
    }
    closest(_sel: string): E | null {
      for (let x: E | null = this; x; x = x.parent) if (x.float) return x;
      return null;
    }
  }
  const body = new E('body');
  const thread = new E('thread', body);
  const ask = new E('r10ask', thread);
  const deny = new E('Deny', ask);
  const composer = new E('composer', thread);
  const holder = new E('the menu’s place', composer);
  const menu = new E('.pop.mmenu', holder, true);
  const seg = new E('effort', menu);
  const item = new E('Codex', menu);
  const banner = new E('a banner', thread);
  const over = (stack: E[], el: E) => drawnOver(stack as unknown as Element[], el as unknown as Element);

  it('the model menu, wider under a theme, over the Deny key beside it: not covered', () => {
    expect(over([seg, menu, holder, deny, ask, thread, body], deny)).toBe(false);
  });
  it('a key inside the menu is judged as any key', () => {
    expect(over([item, menu, holder, composer, thread, body], item)).toBe(false);
    expect(over([banner, item, menu, holder, thread, body], item)).toBe(true);
  });
  it('something of the page itself drawn over a key still covers it', () => {
    expect(over([banner, deny, ask, thread, body], deny)).toBe(true);
    expect(over([deny, ask, thread, body], deny)).toBe(false);
  });
});

// Build 16 (build 15's theme check): a saved theme with pixel letters was refused on a computer because the wider face
// folds the thread bar's tool keys into More, and a folded key counted as hidden.
describe('liveProblems and keys folded into a menu', () => {
  const key = (shown: boolean) => ({ name: 'Files', w: shown ? 28 : 0, h: shown ? 28 : 0, shown, cut: false, frac: shown ? 1 : 0, covered: false, ratio: 7, hover: 0 });
  it('a key folded into More (inside [data-folded]) refuses nothing', () => {
    const el = { isConnected: true, closest: (s: string) => (s === '[data-folded]' ? {} : null) } as unknown as Element;
    expect(liveProblems(new Map([[el, key(true)]]), new Map([[el, key(false)]]))).toEqual([]);
  });
  it('a key hidden anywhere else still refuses the theme', () => {
    const el = { isConnected: true, closest: () => null } as unknown as Element;
    expect(liveProblems(new Map([[el, key(true)]]), new Map([[el, key(false)]]))).toHaveLength(1);
  });
});

describe('computed theme colours', () => {
  it('reads sRGB colours and alpha from translucent surfaces', () => {
    expect(computedColour('color(srgb 0.5 0 1 / 0.37)')).toEqual([127.5, 0, 255, 0.37]);
    expect(computedColour('color(srgb 1 1 1)')).toEqual([255, 255, 255, 1]);
    expect(computedColour('rgba(32, 64, 90, 0.5)')).toEqual([32, 64, 90, 0.5]);
    expect(computedColour('color(srgb 1 2 invalid)')).toBeNull();
  });
});

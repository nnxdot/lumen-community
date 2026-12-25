// The owner's six faults of 2026-11-24 (checks/owner.mjs draws and drives them in a browser). Here, what a browser
// cannot show: the release app's guard on the web view's own keys, and the rules each fix rests on.
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import { browserKey, inReleaseApp } from '../src/lib/guard';
import { WS } from '../src/lib/words-settings';
import { KEY_GROUPS } from '../src/lib/screens/settings/words-r9';

const css = (p: string) => fs.readFileSync(new URL(`../src/${p}`, import.meta.url), 'utf8');
const k = (key: string, m: Partial<Record<'ctrlKey' | 'metaKey' | 'shiftKey' | 'altKey', boolean>> = {}) => ({ key, ctrlKey: false, metaKey: false, shiftKey: false, altKey: false, ...m });

describe("6: the web view's own keys in the release app", () => {
  it('reload, print, find, save, the inspector, back and forward are the web view’s on Windows and Linux', () => {
    for (const e of [k('F5'), k('F5', { ctrlKey: true }), k('r', { ctrlKey: true }), k('R', { ctrlKey: true, shiftKey: true }), k('p', { ctrlKey: true }), k('f', { ctrlKey: true }), k('s', { ctrlKey: true }), k('u', { ctrlKey: true }), k('I', { ctrlKey: true, shiftKey: true }), k('J', { ctrlKey: true, shiftKey: true }), k('C', { ctrlKey: true, shiftKey: true }), k('F12'), k('ArrowLeft', { altKey: true }), k('ArrowRight', { altKey: true }), k('BrowserBack'), k('BrowserRefresh')]) expect(browserKey(e, false), JSON.stringify(e)).toBe(true);
  });
  it('and ⌘R, ⌘P, ⌘F, ⌥⌘I, ⌘[ on a Mac', () => {
    for (const e of [k('r', { metaKey: true }), k('p', { metaKey: true }), k('f', { metaKey: true }), k('i', { metaKey: true, altKey: true }), k('[', { metaKey: true })]) expect(browserKey(e, true), JSON.stringify(e)).toBe(true);
  });
  it("leaves the app's own keys alone: Ctrl K, Ctrl T, Ctrl O, Ctrl A, Ctrl C, Ctrl V, Ctrl `, the letters, Esc and Enter", () => {
    for (const e of [k('k', { ctrlKey: true }), k('t', { ctrlKey: true }), k('o', { ctrlKey: true }), k('a', { ctrlKey: true }), k('c', { ctrlKey: true }), k('v', { ctrlKey: true }), k('x', { ctrlKey: true }), k('z', { ctrlKey: true }), k('`', { ctrlKey: true }), k('j'), k('k'), k('a'), k('Escape'), k('Enter'), k('ArrowLeft'), k('r')]) expect(browserKey(e, false), JSON.stringify(e)).toBe(false);
    for (const e of [k('k', { metaKey: true }), k('t', { metaKey: true }), k('a', { metaKey: true }), k('c', { metaKey: true }), k('r', { ctrlKey: true })]) expect(browserKey(e, true), JSON.stringify(e)).toBe(false);
  });
  it('is off outside the Tauri shell (a browser keeps its keys)', () => {
    expect(inReleaseApp()).toBe(false);
  });
  it('and no picture or icon drags out', () => {
    expect(css('lib/styles/select.css')).toMatch(/img,\s*svg,\s*canvas \{\s*-webkit-user-drag: none;/);
  });
});

describe('the rules each fix rests on', () => {
  it("1: the page selects nothing but what is copied", () => {
    const s = css('lib/styles/select.css');
    expect(s).toMatch(/body \{\s*-webkit-user-select: none;\s*user-select: none;/);
    for (const x of ['.md,', '.bub,', 'pre,', 'code,', '.ln,', '.log,', 'textarea,']) expect(s).toContain(x);
    expect(css('app.css')).toMatch(/@import '\.\/lib\/styles\/shell\.css';[\s\S]*@import '\.\/lib\/styles\/select\.css';/);
  });
  it("2: no menu heading is named `ph`, the phone page's class", () => {
    for (const f of ['lib/screens/ListColumn.svelte', 'lib/places/FilterRow.svelte', 'lib/places/ProjectsMenu.svelte']) expect(css(f)).not.toMatch(/class="ph[" ]/);
    expect(css('lib/styles/inbox.css')).not.toMatch(/\.pop \.ph\b/);
  });
  it("3: a phone's capsule keys are round", () => {
    expect(css('lib/phone/phone.css')).toMatch(/\.ph \.cap2 > \* \{[^}]*border-radius: 17px;/);
  });
  it("4: Settings' Keys lists Ctrl T beside Ctrl K", () => {
    // Round 9 (p14): the keys are grouped by where they work, two keys for one thing on one row.
    expect(KEY_GROUPS.some((g) => g.rows.some(([alts]) => alts.flat().includes('mod K') && alts.flat().includes('mod T')))).toBe(true);
  });
});

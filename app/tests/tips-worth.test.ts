// Sam, 2026-12-04: "cut it down on the tooltips". A tip shows only on a face with no words, on words cut short, and
// on a control that can't be used now (src/lib/ui/tips.ts, worthTip).
import { describe, expect, it } from 'vitest';
import { worthTip } from '../src/lib/ui/tips';

type Fake = { text?: string; disabled?: boolean; ariaDisabled?: boolean; cut?: boolean; childCut?: boolean };
function el(f: Fake): Element {
  const child = { clientWidth: 40, scrollWidth: f.childCut ? 90 : 40 };
  return {
    innerText: f.text ?? '',
    textContent: f.text ?? '',
    disabled: !!f.disabled,
    getAttribute: (n: string) => (n === 'aria-disabled' && f.ariaDisabled ? 'true' : null),
    clientWidth: 100,
    scrollWidth: f.cut ? 180 : 100,
    querySelectorAll: () => [child],
  } as unknown as Element;
}

describe('worthTip', () => {
  it('shows on an icon-only control', () => expect(worthTip(el({ text: '' }))).toBe(true));
  it('shows on a count with no words (the update key)', () => expect(worthTip(el({ text: '12' }))).toBe(true));
  it('hides where the words are on screen already', () => expect(worthTip(el({ text: 'Check again' }))).toBe(false));
  it('shows the whole of words cut short', () => expect(worthTip(el({ text: 'A very long project name', cut: true }))).toBe(true));
  it('shows when a line inside is cut short', () => expect(worthTip(el({ text: 'Claude Code', childCut: true }))).toBe(true));
  it('shows why a control can not be used now', () => {
    expect(worthTip(el({ text: 'Save', ariaDisabled: true }))).toBe(true);
    expect(worthTip(el({ text: 'Save', disabled: true }))).toBe(true);
  });
});

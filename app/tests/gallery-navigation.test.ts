import { expect, it } from 'vitest';
import { barTravel } from '../src/lib/phone/recede';
import { paneSize } from '../src/lib/phone/pane-size';
import { menuChord, threadLink } from '../src/lib/context/shortcuts';

it('keeps the bar through jitter and reveals it on return, focus or a list boundary', () => {
  const travel = barTravel(0);
  expect([10, 67, 85, 96, 90, 84].map(y => travel(y, 450))).toEqual([false, false, true, true, true, false]);
  expect(travel(148, 450)).toBe(true);
  expect(travel(148, 450, true)).toBe(false);
  expect(travel(305, 450)).toBe(true);
  expect(travel(490, 450)).toBe(false);
  expect(travel(-10, 450)).toBe(false);
  expect(travel(15, 20)).toBe(false);
});

it('clamps both panes after rotation and keeps the seam out of the available room', () => {
  expect(paneSize(660, .5)).toBeNull();
  expect(paneSize(820, 1 / 3)?.left).toBe(320);
  expect(paneSize(820, 2 / 3)?.left).toBe(480);
  expect(paneSize(1220, 2 / 3)?.left).toBe(800);
  expect(paneSize(820, Number.NaN)?.left).toBe(400);
});

it('leaves typeahead and repeating keys alone and matches platform copy keys', () => {
  const key = { key: 'r', code: 'KeyR', ctrlKey: false, metaKey: false, shiftKey: false, altKey: false, repeat: false, isComposing: false };
  expect(menuChord(key, 'windows')).toBeUndefined();
  expect(menuChord({ ...key, altKey: true, repeat: true }, 'windows')).toBeUndefined();
  expect(menuChord({ ...key, altKey: true, key: '®' }, 'mac')).toBe('Alt+R');
  expect(menuChord({ ...key, key: 'c', metaKey: true }, 'mac')).toBe('Meta+C');
  expect(menuChord({ ...key, key: 'c', ctrlKey: true }, 'linux')).toBe('Control+C');
  expect(threadLink('t-12_ab')).toBe('lumen-community://thread/t-12_ab');
  for (const bad of ['', 't?allow=1', 'a/b', 'x'.repeat(65)]) expect(threadLink(bad)).toBeUndefined();
});

// The MockEngine for a debug build of the app opened with ?data=, loaded only then.
import { MockEngine } from './MockEngine';
import { DATA_NAMES, world, type DataName } from './sets';
import { cards } from './cards';
import { catalogue } from './catalogue-r12';
import { boatWorld } from './boat';

/** The demo a phone's Connect screen offers: the demo data, as a phone sees it. */
export function demoMock() {
  return new MockEngine(world('demo'), { client: true });
}

export function mockFor(search: URLSearchParams) {
  const q = search.get('data') as DataName | null;
  const data: DataName = q && DATA_NAMES.includes(q) ? q : 'demo';
  // Round 9, lane cards: `cards` and `cards-worst`, kept here so the first chunk does not carry them (mock/cards.ts).
  const w = (q as string) === 'cards' ? cards(Date.now()) : (q as string) === 'cards-worst' ? cards(Date.now(), true) : world(data);
  // r12-settings: OpenCode with a full catalogue, for the model menu's check and pictures.
  if (search.get('models') === 'catalogue') catalogue(w);
  // Round 26, lane boat: `boat=running|stopped|none|many|off|missing`, the built-in add-on's scenes (mock/boat.ts).
  if (search.get('boat')) boatWorld(w, search.get('boat')!);
  // r17-terms: `guest=1`, a guest's connection.
  return new MockEngine(w, { still: search.has('still'), speed: Number(search.get('speed') ?? 1), ...(search.get('guest') === '1' ? { guest: true } : {}) });
}

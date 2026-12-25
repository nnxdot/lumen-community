import type { App } from '../../state/app.svelte';
import { readPrompt } from './prompt-link';

// A native link can arrive before the first snapshot. Scope it to this app, and
// don't write an incoming prompt to draft storage until the recipient accepts.
class Offer {
  link = $state('');
}
const offers = new WeakMap<App, Offer>();
export function promptOffer(app: App) {
  let offer = offers.get(app);
  if (!offer) offers.set(app, offer = new Offer());
  return offer;
}
export function offerPrompt(app: App, link: string) {
  if (!readPrompt(link) || app.guest) return app.warn('Could not open this prompt link.');
  const offer = promptOffer(app);
  if (offer.link) return app.warn('Review the current prompt link first.');
  offer.link = link;
}

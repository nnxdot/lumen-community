// Round 27 (lane picker, item 81 with 71, 72, 73, 77 F and 79): the words the model picker adds.
import { n0 } from './words';
import { effortName } from './words-compose';

export const WPK = {
  /** The search at the picker's top, over every model (in Favourites, over the favourites). */
  searchAll: 'Search every model',
  searchFav: 'Search your favourites',
  /** The heading over what the search found. */
  found: (n: number) => (n === 0 ? 'No model matches' : n === 1 ? '1 model matches' : `${n0(n)} models match`),
  favFound: (n: number) => (n === 0 ? 'None of your favourites match' : n === 1 ? '1 of your favourites matches' : `${n0(n)} of your favourites match`),
  clear: 'Clear the search',
  /** Where a model comes from, for a screen reader beside its tag. */
  from: (where: string) => `From ${where}`,
  /** Lumen's own menu for the words in the search. */
  words: 'The words in the search',
  cut: 'Cut',
  copy: 'Copy',
  paste: 'Paste',
  selectAll: 'Select all',
  /** The effort capsule, for a screen reader: the level it is on, or the model's own. */
  capsule: (level: string) => `Effort: ${level}`,
  /** A level's name in the capsule and under it. */
  level: (e: string) => (e.toLowerCase() === 'xhigh' ? 'Extra high' : effortName(e)),
};

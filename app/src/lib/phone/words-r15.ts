// Round 15, lane r15-phone (docs/reports/R15-PHONE.md): the words of the Fold strip's More places and Android's Stay
// connected, always on. A module of its own. The same rules as words.ts.
import { n0 } from '../words';

export const W15 = {
  // 4: the places that do not fit the Fold's strip
  morePlaces: 'More places',
  morePlacesN: (n: number) => `More places, ${n0(n)} waiting`,
};

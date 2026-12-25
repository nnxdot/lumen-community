// Round 15, lane desk (item 5): the words of several projects shown at once, in the project picker, its menu, the
// list's heading and the phone's filter sheet.
import { n0, plural } from '../words';

export const WPK = {
  /** The picker's key and the list's heading with several projects chosen. */
  several: (n: number) => plural(n, 'project', 'projects'),
  /** The picker's tooltip and name with several chosen: the names while they are few, else the count. */
  showing: (names: string[]) => (names.length <= 3 ? `Showing ${names.join(', ')}` : `Showing ${n0(names.length)} projects`),
  /** A project's row in the menu: how many of its threads ask (round 15 join: it said "1 asks"). */
  asks: (n: number) => plural(n, 'ask', 'asks'),
  /** The marks past the three the key draws. */
  more: (n: number) => `+${n0(n)}`,
  /** A row's check box: adds the project to what the list shows, or takes it out. */
  tick: (name: string) => `Show ${name} with the others`,
};

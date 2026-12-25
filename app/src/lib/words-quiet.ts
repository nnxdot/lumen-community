// r12-activity (concept 1): the quiet activity list's own words (screens/Steps.svelte).
import { n0 } from './words';

export const WQ = {
  readN: (n: number) => `Read ${n0(n)} files`,
  failed: 'Failed:',
  exit: (code: number) => `exit ${code}`,
  earlier: (n: number) => (n === 1 ? 'Show 1 earlier step' : `Show ${n0(n)} earlier steps`),
  /** (7) When a reply answered, from the app's short age ("6m", "now", "21 Nov"). */
  ago: (age: string) => (age === 'now' ? 'just now' : /^\d+[mhd]$/.test(age) ? `${age} ago` : age),
};

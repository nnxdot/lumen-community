// Side by Side (round 9: SHELL-11, PANELS-50): up to four threads in one window, each with its own message box. Which
// threads it shows (split-ids.svelte.ts, the one part in the first script), how many at most, and whether a screen is
// drawn inside one of its columns or a window of its own (which have no side chat pane, Side by Side or window items).
import { getContext, setContext } from 'svelte';
export { split } from './split-ids.svelte';

export const MOST = 4;

const COLUMN = Symbol('lumen-column');
export const markColumn = () => setContext(COLUMN, true);
export const inColumn = () => getContext<boolean | undefined>(COLUMN) === true;

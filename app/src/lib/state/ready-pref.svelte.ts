// Round 20 (readyview): the device's choice of what a ready thread opens to, read once and kept in step with
// Settings, so every place that opens one follows it at once. ready-opens.ts has the rule.
import { readyStore, readyStored, type ReadyOpens } from './ready-opens';

export const readyPref = $state<{ v: ReadyOpens }>({ v: readyStored() });

export function setReadyPref(v: ReadyOpens) {
  readyPref.v = v;
  readyStore(v);
}

/** After the page's storage was cleared or changed under it (a checker's restart in place). */
export function rereadReadyPref() {
  readyPref.v = readyStored();
}

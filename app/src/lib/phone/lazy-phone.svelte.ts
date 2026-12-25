// A phone's page for a review (round 24: what waits on her opens as its thread), its sheets and its Machines page: loaded when first shown, not
// with the phone's own first code (round 9, lane fix: the phone's cap); and while the page is idle
// (lazy.svelte.ts `preloadWhenIdle`). The Fold keeps them in its own. A module of the phone's, not the first script's.
import type { Component } from 'svelte';

class Later {
  c = $state.raw<Component<any> | null>(null);
  private p: Promise<void> | null = null;
  constructor(private load: () => Promise<{ default: Component<any> }>) {}
  get() {
    this.p ??= this.load().then((m) => {
      this.c = m.default;
    });
    return this.p;
  }
}
export const PReviewL = new Later(() => import('./PReview.svelte'));
export const PSheets = new Later(() => import('./Sheets.svelte'));
export const PMachines = new Later(() => import('./Machines.svelte'));
export function preloadPhone() {
  for (const l of [PSheets, PReviewL, PMachines]) void l.get();
}

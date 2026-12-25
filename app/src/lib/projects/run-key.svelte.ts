// PROJECTS.md: the Run key at the top of a computer's thread, loaded once a computer first shows a thread whose project
// has scripts (so a phone's thread, and a computer's first page, carry none of it).
import type { Component } from 'svelte';

class Late {
  c = $state.raw<Component<{ id: string }> | null>(null);
  private p: Promise<void> | null = null;
  get() {
    this.p ??= import('./RunKey.svelte').then((m) => void (this.c = m.default));
    return this.p;
  }
}
export const RunKey = new Late();

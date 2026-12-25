// Round 10 (lane r10-list): the list's pop-ups and the Threads place's chips, each loaded when first needed (the
// first script's cap, checks/pperf.mjs), and which pop-up is open. One at a time: opening one closes another.
import type { Component } from 'svelte';

type Loader = () => Promise<{ default: Component<any> }>;
class Lazy {
  c = $state.raw<Component<any> | null>(null);
  private p: Promise<void> | null = null;
  constructor(private load: Loader) {}
  get() {
    this.p ??= this.load().then((m) => {
      this.c = m.default;
    });
    return this.p;
  }
}
export const ProjectsMenu = new Lazy(() => import('./ProjectsMenu.svelte'));
export const MachinesList = new Lazy(() => import('./MachinesList.svelte'));
export const UsageCardPop = new Lazy(() => import('./UsageCardPop.svelte'));
export const ThreadChips = new Lazy(() => import('./ThreadChips.svelte'));

export type PopName = 'projects' | 'machines' | 'usage';
/** The pop-up open and the key it opened from. */
export const pops = $state<{ open: PopName | null; from: HTMLElement | null }>({ open: null, from: null });

const loaders: Record<PopName, Lazy> = { projects: ProjectsMenu, machines: MachinesList, usage: UsageCardPop };
export function openPop(name: PopName, from: HTMLElement) {
  if (pops.open === name) return closePop();
  void loaders[name].get().then(() => {
    pops.from = from;
    pops.open = name;
  });
}
export function closePop() {
  pops.open = null;
}

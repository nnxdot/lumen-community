import type { App } from '../state/app.svelte';
class Controls {
  fallback = $state.raw<{ id:string; from:string; target:string; prior?:string } | null>(null);
}
const stores = new WeakMap<App,Controls>();
export function controls(app: App) {
  if (!stores.has(app)) stores.set(app,new Controls());
  return stores.get(app)!;
}

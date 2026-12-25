// The full usage view (POLISH.md 65): loaded when first opened, with its stylesheet. A pop-over beside the sidebar's
// card on a computer (screens/UsagePop.svelte, drawn by Host), a sheet on a phone and a Fold (phone/Sheets.svelte).
import { refreshModels } from './machine-agents.svelte';
import type { App } from './app.svelte';
import { UsagePop, UsageView } from './lazy.svelte';
import { hasUsage, inUsage, readShown } from '../usage';
export { UsagePop, UsageView };

// Local to this device, like Left / Used.
const hideKey = 'lumen.usage.hideUnused';
function readHideUnused() {
  try { return localStorage.getItem(hideKey) === '1'; } catch { return false; }
}
export const usagePop = $state({ open: false, shown: readShown(), hideUnused: readHideUnused() });
export function toggleUnused() {
  usagePop.hideUnused = !usagePop.hideUnused;
  try {
    if (usagePop.hideUnused) localStorage.setItem(hideKey, '1');
    else localStorage.removeItem(hideKey);
  } catch { /* Storage disabled. Keep this session's preference. */ }
}

// Filter before counting, sorting or building accessible names on every surface.
// Keep an entry point for switching back even when every account is hidden.
export function usageRows(app: App) {
  const eligible = app.usage.filter(u => inUsage(u, app.agent(u.agentId)));
  const visible = usagePop.hideUnused ? eligible.filter(hasUsage) : eligible;
  return { eligible, visible, allHidden: eligible.length > 0 && !visible.length };
}

let opener: HTMLElement | null = null;
export const usageOpener = () => opener;

export function openUsage(app: App, from?: HTMLElement | null) {
  if (app.layout !== 'computer') {
    void UsageView.get();
    app.openSheet('usage');
    return;
  }
  opener = from ?? (document.activeElement instanceof HTMLElement ? document.activeElement : null);
  void UsagePop.get().then(() => (usagePop.open = true));
}
export function closeUsage() {
  usagePop.open = false;
}

// Reuse the model picker's per-account debounce, including when moving from compact to expanded Usage.
export function watchTickets(app: App, background = false) {
  const refresh = () => {
    if (document.hidden || app.guest || app.status !== 'open') return;
    for (const a of app.agents) {
      if (a.installed && a.id.split('~')[0] === 'codex') void refreshModels(app, undefined, a.id);
    }
  };
  if (!background) queueMicrotask(refresh);
  const timer = setInterval(refresh, background ? 180_000 : 65_000);
  document.addEventListener('visibilitychange', refresh);
  return () => { clearInterval(timer); document.removeEventListener('visibilitychange', refresh); };
}

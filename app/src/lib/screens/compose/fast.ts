import type { Agent, Usage } from '../../protocol/types';
import type { App, NewThread } from '../../state/app.svelte';
import { agentsOn, newThreadMachine } from '../../state/machine-agents.svelte';

export function fastModel(agent?: Agent, model?: string) {
  if (!agent?.installed || agent.problem) return;
  return agent.models.find(m => m.id === (model ?? agent.defaultModel) && m.fastTier);
}

export function draftFast(n: NewThread, machine: string | undefined) {
  const f = n.fastChoice;
  return f && f.machine === machine && f.agent === n.agentId && f.model === n.model ? f.id : undefined;
}

// A draft may outlive a sign-in, a provider update or a change to its default model.
// Never silently pin an old default or start a paid tier no longer shown in the picker.
export function fastForSend(app: App, n: NewThread) {
  const machine = app.project(n.projectId)?.machineId ?? n.machineId;
  const id = draftFast(n, machine);
  if (!id || app.guest) return;
  const agent = agentsOn(app, machine)?.find(a => a.id === n.agentId);
  return fastModel(agent, n.model)?.id === id ? id : undefined;
}

export function setDraftFast(app: App, id: string, on: boolean) {
  const n = app.newThread;
  if (!n) return;
  n.fastChoice = on ? { machine: newThreadMachine(app), agent: n.agentId, model: n.model, id } : undefined;
}

export function depleted(u: Usage | undefined, now: number) {
  return !!u?.resetTickets?.count && u.readable && u.windows.some(w => w.usedPct >= 100 && (!w.resetsAt || w.resetsAt > now));
}

// One recognizer for the existing button. A scroll, cancellation or extra touch never changes speed.
export function holdFast(node: HTMLElement, toggle: () => void) {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let x = 0, y = 0, swallow = false;
  function cancel() { clearTimeout(timer); timer = undefined; }
  function down(e: PointerEvent) {
    cancel();
    swallow = false;
    if (!e.isPrimary || e.pointerType !== 'touch') return;
    x = e.clientX; y = e.clientY;
    timer = setTimeout(() => { timer = undefined; swallow = true; toggle(); }, 550);
  }
  function move(e: PointerEvent) {
    if (Math.hypot(e.clientX - x, e.clientY - y) > 8) cancel();
  }
  function click(e: MouseEvent) {
    if (swallow && e.detail !== 0) { e.preventDefault(); e.stopImmediatePropagation(); }
    swallow = false;
  }
  function menu(e: MouseEvent) { if (timer || swallow) e.preventDefault(); }
  node.addEventListener('pointerdown', down);
  node.addEventListener('pointermove', move);
  node.addEventListener('pointerup', cancel);
  node.addEventListener('pointercancel', cancel);
  node.addEventListener('contextmenu', menu);
  node.addEventListener('click', click, true);
  return () => {
    cancel();
    node.removeEventListener('pointerdown', down);
    node.removeEventListener('pointermove', move);
    node.removeEventListener('pointerup', cancel);
    node.removeEventListener('pointercancel', cancel);
    node.removeEventListener('contextmenu', menu);
    node.removeEventListener('click', click, true);
  };
}

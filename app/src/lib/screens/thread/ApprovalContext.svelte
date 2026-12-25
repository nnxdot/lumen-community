<script lang="ts">
  import type { RequestPending, Scope, ThreadShell } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import { fields } from './fields.svelte';
  import { approvalScope } from './approval';
  import { whatOf } from './req';
  import Icon from '../../ui/Icon.svelte';

  let { pd, shell, scope = 'once', planLevel, targetShown = false }: {
    pd: RequestPending; shell?: ThreadShell; scope?: Scope; planLevel?: string; targetShown?: boolean;
  } = $props();
  const app = useApp();
  const project = $derived(app.project(shell?.projectId)?.name);
  const machine = $derived(app.machine(shell?.machineId)?.name);
  const location = $derived(targetShown ? '' : pd.reach?.computer ?? pd.computer?.computer ??
    [fields.machine && machine, fields.project && project].filter(Boolean).join(' · '));
  const grant = $derived(planLevel ? 'Build with ' + planLevel : approvalScope(pd, scope, project));
</script>

<div class="approval-context">
  {#if pd.reason?.trim() && pd.reason !== whatOf(pd) && !(targetShown && pd.computer)}
    <div class="why"><b>Reason</b> <bdi>{pd.reason}</bdi></div>
  {/if}
  {#if location}
    <div><Icon name="laptop" size={14} /><bdi>{location}</bdi></div>
  {/if}
  <div class="grant" aria-live="polite" aria-atomic="true">
    <Icon name="shield-check" size={14} /><span>Scope · <bdi>{grant}</bdi></span>
  </div>
</div>

<style>
  .approval-context { display:grid; gap:5px; margin:10px 0; font:400 12.5px/1.48 var(--font-sans); color:var(--color-m1); }
  :global(.plancard) .approval-context { margin-inline:12px; }
  :global(.curq) .approval-context { margin:0; }
  .approval-context > div { display:flex; align-items:flex-start; gap:7px; min-width:0; overflow-wrap:anywhere; }
  .approval-context :global(.ic) { flex:none; margin-top:2px; }
  bdi { white-space:pre-wrap; }
  .grant { color:var(--color-tx); font-weight:540; }
  .grant :global(.ic) { color:var(--color-amber); }
  .why { flex-wrap:wrap; }
  .why b { font-weight:600; }
</style>

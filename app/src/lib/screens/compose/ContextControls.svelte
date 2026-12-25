<script lang="ts">
  import { compactEnabled, setCompact } from './idle-compact.svelte';
  import { onMount } from 'svelte';
  import { WSP } from '../../words-speed';
  import { useApp } from '../../state/context';
  import type { Params, Reply } from '../../protocol/types';
  import Icon from '../../ui/Icon.svelte';

  let { id, agent, close, keep, mode = 'usage' }: { id: string; agent: string; close: () => void; keep?: () => void; mode?: 'usage' | 'compact' } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const busy = $derived(!s || s.run === 'working' || s.run === 'waiting' || !!s.queued || !!s.waitingOn
    || s.attention.kind === 'request' || s.attention.kind === 'question');
  let data = $state<Reply<'thread.context'>>();
  let objective = $state('');
  let pending = $state(false);
  let error = $state('');
  let expanded = $state(false);
  const uid = $props.id();
  let disposed = false;

  onMount(() => {
    void change('get');
    return () => { disposed = true; };
  });

  async function change(action: Params<'thread.context'>['action']) {
    if (pending || (action !== 'get' && busy)) return;
    pending = true;
    error = '';
    try {
      const result = await app.engine.call('thread.context', { id, action,
        ...(action === 'set' ? { objective: objective.trim() } : {}) });
      if (disposed) return;
      if (action === 'get') {
        data = result;
        objective = result.objective ?? '';
      } else {
        // The turn itself reports whether the provider confirmed the change.
        close();
      }
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      pending = false;
    }
  }
</script>

<div class="controls" class:touch={app.layout !== 'computer'}>
  {#if agent === 'codex' || agent === 'claude' || s?.context?.size || compactEnabled(agent)}
    <label class="idle41"><input type="checkbox" checked={compactEnabled(agent)} onchange={e => setCompact(agent,e.currentTarget.checked)}/>
      <span>Background compaction for {app.agentName(agent)}<br/>
      <small>Summarize recently opened conversations after 90 seconds idle at 85% context. May use tokens.</small></span>
    </label>
  {:else}
    <small>Manual compaction may use tokens. Background compaction needs context usage from the agent.</small>
  {/if}
  {#if data}
    <div class="actions">
      <button class="btn pri k compact-now" disabled={pending || busy || !data.resumable} onclick={() => change('compact')}>
        <svg width="16" height="16" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="m6 3 4 4 4-4M3 10h14m-11 7 4-4 4 4"/>
        </svg>
        {s?.compacting && s.run === 'working' ? WSP.compacting : 'Compact now'}
      </button>
      {#if keep}
        <button class="btn out k" disabled={pending || busy} onclick={() => { close(); keep?.(); }}>Keep</button>
      {/if}
    </div>
    {#if !busy && !data.resumable}<span role="status">Start a session with a message first.</span>{/if}
    {#if agent === 'codex' && mode === 'usage'}
      <button class="settings k inset-row" aria-expanded={expanded} onclick={() => expanded = !expanded}>
        Codex goal
        <span class="value">{data.status ?? (data.objective ? 'Set' : 'Not set')}</span>
        <Icon name={expanded ? 'chevron-up' : 'chevron-down'} size={14} />
      </button>
      {#if expanded}
        <label for="{uid}-goal">Goal for this thread</label>
        <textarea class="field bidi" id="{uid}-goal" rows="3" maxlength="4000" disabled={pending} aria-describedby="{uid}-goal-help"
          placeholder="What must be true when Codex finishes?" bind:value={objective}></textarea>
        <span id="{uid}-goal-help">Codex keeps this goal across turns. Replacing it resets goal usage. Clear it before switching models.</span>
        <div class="actions">
          <button class="btn out k" disabled={busy || pending || !objective.trim() || objective.trim() === data.objective} onclick={() => change('set')}>{data.objective ? 'Replace goal' : 'Set goal'}</button>
          {#if data.objective}
            {#if data.status === 'active'}
              <button class="btn out k" disabled={busy || pending} onclick={() => change('pause')}>Pause</button>
            {:else if data.status === 'paused'}
              <button class="btn out k" disabled={busy || pending} onclick={() => change('resume')}>Resume</button>
            {/if}
            <button class="lk red k" disabled={busy || pending} onclick={() => change('clear')}>Clear goal</button>
          {/if}
        </div>
      {/if}
    {/if}
    {#if busy}<span role="status">Available after this turn and any pending requests.</span>{/if}
  {/if}
  {#if pending}<span role="status">{data ? 'Sending request…' : 'Loading context settings…'}</span>{/if}
  {#if error}
    <span class="bad" role="alert">{error}</span>
    {#if !data}<button class="lk k" onclick={() => change('get')}>Retry</button>{/if}
  {/if}
</div>

<style>
  .idle41 {display:flex; align-items:flex-start; gap:8px; margin:8px 0; font-size:13px}
  .idle41 small {color:var(--color-m1)}
  .controls { display: grid; grid-template-columns: minmax(0, 1fr); gap: 8px; margin-top: 12px; color: var(--color-m1); font-size: 13px; line-height: 1.45; overflow-wrap: anywhere; }
  .actions, .settings { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; }
  .compact-now { flex: 1 1 auto; justify-content: center; gap: 6px; min-height: 34px; }
  .settings { border-top: 1px solid var(--color-rule); padding-block: 10px 4px; text-align: start; }
  .settings, label { font-weight: 550; color: var(--color-tx); }
  .settings:hover { color: var(--color-acc-tx); }
  .value { margin-inline-start: auto; color: var(--color-m1); font-weight: 400; }
  .field { color: var(--color-tx); min-height: 34px; }
  textarea.field { height: auto; padding-block: 8px; resize: vertical; line-height: 1.45; }
  .controls button:disabled { opacity: .55; }
  .bad { color: var(--color-red); }
  .touch { font-size: 14px; }
  .touch button, .touch .field { min-height: 44px; }
  .touch .field { font-size: 16px; }
</style>

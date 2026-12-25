<script lang="ts">
  import { useApp } from '../state/context';
  import { ups } from '../state/updates.svelte';
  import { changeChannel, live, refresh } from './store.svelte';
  import { invoke } from '../shell/invoke';
  import { feedback } from './live';
  import type { UpdateChannel } from '../protocol/types';
  import Flight from './Flight.svelte';
  import R9Sheet from '../screens/settings/R9Sheet.svelte';

  const app = useApp();
  const computerUpdate = $derived(app.has('updates') && !app.client ? ups(app).s : null);
  const device = $derived(live.device);
  const channel = $derived(app.client ? device?.channel : computerUpdate?.channel);
  const active = $derived(device?.view?.active);
  const busy = $derived(computerUpdate && ['checking', 'installing', 'downloading'].includes(computerUpdate.phase));
  let target = $state<UpdateChannel | null>(null);
  let pending = $state(false);
  let composing = $state(false);
  let message = $state('');
  let report = $state.raw<ReturnType<typeof feedback>>(null);
  let error = $state('');
  let result = $state('');

  async function confirm() {
    if (!target || pending) return;
    pending = true;
    error = '';
    try {
      await changeChannel(app, target);
      target = null;
      message = '';
      report = null;
      composing = false;
      result = '';
    } catch (e) {
      error = e instanceof Error ? e.message : 'Could not change channels. Try again.';
    } finally { pending = false; }
  }

  async function send(copy: boolean) {
    if (pending || !report) return;
    pending = true;
    error = '';
    try {
      if (copy) await navigator.clipboard.writeText(JSON.stringify(report, null, 2));
      else await invoke('shell_beta_feedback', { report });
      result = copy ? 'Report copied.' : 'Feedback sent.';
      composing = false;
      message = '';
      report = null;
    } catch (e) {
      error = typeof e === 'string' ? e : copy ? 'Could not copy the report.' : 'Could not send feedback.';
    } finally { pending = false; }
  }
</script>

{#if channel && !app.guest && !app.demo}
  <h4 class="hd">Updates on this device</h4>
  <div class="card channel flex flex-col gap-8 p-12 text-m1 wrap-anywhere">
    <div class="flex flex-wrap items-center justify-between gap-8">
      <div class="release-title"><Flight compact/><div><b class="text-tx">{channel === 'beta' ? 'Beta' : 'Stable'}</b>
        {#if device?.build}<span class="build">Build {device.build}</span>{/if}
        <p>{channel === 'beta' ? 'Early access to new features' : 'Regular releases'}</p></div></div>
      <button class="btn out k" disabled={pending || !!busy} onclick={() => { error = ''; target = channel === 'beta' ? 'stable' : 'beta'; }}>
        {channel === 'beta' ? 'Switch to Stable' : 'Join Beta'}
      </button>
    </div>
    {#if app.client}
      <p>Live updates and release notes follow this channel. Install new app builds separately. Your connected computer keeps its own settings.</p>
      {#if device?.release?.notes}
        <details><summary class="k">Build {device.release.build} release notes</summary><p class="whitespace-pre-wrap">{device.release.notes}</p></details>
      {/if}
    {/if}
    {#if device?.enabled}
      <div class="flex flex-wrap items-center justify-between gap-8">
        <span class="num">Live revision {active?.revision ?? 0}{device.view?.rolledBack ? ' · Rolled back' : ''}</span>
        <button class="btn out k" disabled={pending || live.checking} onclick={() => refresh('check')}>{live.checking ? 'Checking' : 'Check live updates'}</button>
      </div>
      {#if active}
        {#if active.notes}<p class="whitespace-pre-wrap">{active.notes}</p>{/if}
        <div><button class="btn out k" disabled={pending} onclick={() => refresh('rollback')}>
          {device.view?.previous ? `Roll back to revision ${device.view.previous}` : 'Restore built-in interface'}
        </button></div>
      {/if}
    {:else if device}
      <p>Live updates are unavailable in this build.</p>
    {/if}
    {#if live.error || device?.issue}<p role="status">{live.error || device?.issue}</p>{/if}
    {#if channel === 'beta' && device?.channel === 'beta'}
      <button class="feedback-link k" onclick={() => { result = ''; error = ''; composing = true; }}>Give Beta feedback <span aria-hidden="true">→</span></button>
    {/if}
    {#if result}<p role="status">{result}</p>{/if}
  </div>
{/if}

{#if target}
  <R9Sheet title={target === 'beta' ? 'Join Beta on this device?' : 'Switch back to Stable?'} onClose={() => target = null}>
    {#if target === 'beta'}
      <p>Try releases and live updates earlier. Some changes may be unfinished. You can leave Beta at any time.</p>
    {:else}
      <p>Beta live changes stop now. Your current build stays installed until a newer Stable build is available. Lumen keeps your data and cancels any pending Lumen update or restart.</p>
    {/if}
    <p class="mt-8">Only this device changes.</p>
    {#if error}<p role="alert">{error}</p>{/if}
    <div class="row wnk flex-wrap">
      <button class="btn out k" disabled={pending} onclick={() => target = null}>Cancel</button>
      <button class="btn pri k" disabled={pending} onclick={confirm}>{target === 'beta' ? 'Join Beta' : 'Switch to Stable'}</button>
    </div>
  </R9Sheet>
{/if}

{#if composing && device?.channel === 'beta'}
  <R9Sheet title={report ? 'Review Beta feedback' : 'Beta feedback'} onClose={() => { composing = false; report = null; }}>
    <div class="report flex flex-col gap-8 wrap-anywhere">
      <Flight/>
      <h3>{report ? 'Ready to share?' : 'How’s the beta going?'}</h3>
      {#if report}
        <p class="build">Beta · Build {report.build} · Revision {report.revision} · {report.device}</p>
        <p class="review whitespace-pre-wrap select-text">{report.message}</p>
        <p>{device.destination ? `Send these details and your message to ${device.destination}` : 'Sending is unavailable in this build. You can copy the reviewed report.'}</p>
        <div class="row wnk flex-wrap">
          <button class="btn out k" disabled={pending} onclick={() => { error = ''; report = null; }}>Edit</button>
          <button class="btn out k" disabled={pending} onclick={() => send(true)}>Copy report</button>
          {#if device.destination}<button class="btn pri k" disabled={pending} onclick={() => send(false)}>Send feedback</button>{/if}
        </div>
      {:else}
        <label class="flex flex-col gap-8">
          {active?.payload.feedbackHint || 'What happened and what did you expect?'}
          <textarea class="field w-full min-h-96" maxlength="4000" placeholder="I was trying to…" rows="5" bind:value={message}></textarea>
        </label>
        <div class="guidance"><span>Leave out private information.</span><span class="num">{message.length} / 4000</span></div>
        <p class="meta">You’ll review your message, build, live revision, platform and channel before sharing.</p>
        <div><button class="btn pri k" disabled={!message.trim() || pending} onclick={() => { if (device) report = feedback(device, message); }}>Review feedback</button></div>
      {/if}
      {#if error}<p role="alert">{error}</p>{/if}
    </div>
  </R9Sheet>
{/if}

<style>
  .channel { padding: 14px 16px; line-height:1.45; font-size:13px; container-type:inline-size; }
  .release-title { display:flex; align-items:center; gap:10px; }
  .release-title b { font-size:16px; }
  .release-title p { margin:3px 0; }
  .build {display:inline-block; margin-left:7px; background:var(--color-acc-pale); color:var(--color-acc-tx); padding:2px 8px; border-radius:var(--radius-10); font-size:12px; font-weight:550}
  .feedback-link { display:flex; align-items:center; justify-content:space-between; gap:8px; color:var(--color-acc-tx); font-weight:550; padding:12px 0 0; border-top:1px solid var(--color-rule); min-height:40px; }
  .feedback-link span { font-size:18px; }
  .report {width:min(100%,540px); margin:0 auto; padding:6px 0 16px; font-size:14px;}
  .report h3 {font-size:20px; font-weight:600; text-align:center; margin:0 0 12px;}
  .report .build {align-self:center; margin:0 0 8px}
  .report textarea,.review {padding:14px; font:inherit; line-height:1.5; min-height:136px; border-radius:var(--radius-10); background:var(--color-s1);}
  .guidance {display:flex; justify-content:space-between; gap:8px;}
  .guidance .num {white-space:nowrap;}
  .meta,.guidance {font-size:12.5px; line-height:1.5; color:var(--color-m1);}
  .meta {margin:6px 0}
  .report button {min-height:40px}
  @container (max-width:370px) { .release-title {gap:4px} .release-title :global(svg) {width:54px} }
</style>

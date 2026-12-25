<script lang="ts">
  import { useApp } from '../../state/context';
  import AgentPic from '../../ui/AgentPic.svelte';
  import Icon from '../../ui/Icon.svelte';
  import Markdown from '../../markdown/Markdown.svelte';
  import { duration } from '../../time';
  import { helperName } from '../../words-steps';
  import { sidesOf } from '../side/side.svelte';
  import type { HelperResult } from '../thread/parts';
  import { answerOf } from './strip';
  import { plainLine } from './stepline';
  import { replyText } from './reply-text';

  let { result }: { result: HelperResult } = $props();
  const app = useApp();
  const sides = sidesOf(app);
  const step = $derived(result.step);
  const side = $derived(step.thread ? sides.shell(step.thread) : undefined);
  const agent = $derived(step.remote?.agentId ?? side?.agentId ?? result.agentId);
  const model = $derived(step.remote?.model ?? side?.model);
  const name = $derived(model ? app.modelName(agent, model) : step.title ? helperName(step) : app.agentName(agent));
  const source = $derived([app.agentName(agent), step.remote?.computer].filter(t => t && t !== name).join(' · '));
  const ok = $derived(step.state === 'ok');
  const failed = $derived(step.state === 'failed' || step.state === 'denied');
  const status = $derived(ok ? 'Finished' : failed ? 'Failed' : 'Stopped');
  const answer = $derived(replyText(answerOf(step) || step.remote?.last || '').trim());
  const why = $derived(replyText(step.why ?? '').trim());
  const task = $derived(step.detail?.trim() ?? '');
  const preview = $derived(plainLine((why || answer || task).split('\n', 1)[0]));
  let open = $state(false);
</script>

<div class="helper-report" data-cx={'m:' + result.key.split(':')[1]} data-helper-result={result.key} data-reply-body={(answer || why || task).slice(0, 4001)} class:ok class:failed>
  <button type="button" class="k report-toggle" aria-expanded={open} onclick={() => open = !open}>
    <span class="mark" aria-hidden="true">
      <AgentPic agentId={agent} size={21} />
      <span class="badge"><Icon name={ok ? 'check' : failed ? 'x' : 'square'} size={11} /></span>
    </span>
    <span class="who">
      <b>{name}</b><span class="outcome">{status}</span>
      {#if step.ms != null}<span class="elapsed">{duration(step.ms)}</span>{/if}
    </span>
    <span class="chev"><Icon name="chevron-down" size={15} /></span>
    {#if !open && preview}<span class="preview">{preview}</span>{/if}
  </button>
  {#if open}
    <div class="report-body">
      {#if task || source}<div class="job">{[task, source].filter(Boolean).join(' · ')}</div>{/if}
      {#if why && why !== answer}<div class="reason">{why}</div>{/if}
      {#if answer}<Markdown thread={step.thread} text={answer} />
      {:else if !why}<div>No reply returned.</div>{/if}
    </div>
  {/if}
</div>

<style>
  .helper-report {
    --tone: var(--color-m1);
    container-type: inline-size;
    margin: 12px 0;
    min-width: 0;
    background: var(--color-raise);
    color: var(--color-tx);
    border: 1px solid var(--color-line);
    border-radius: var(--radius-14);
    box-shadow: 0 2px 4px color-mix(in srgb, currentColor 4%, transparent);
  }
  .helper-report.ok { --tone: var(--color-green); }
  .helper-report.failed { --tone: var(--color-red); }
  .report-toggle.k {
    display: grid;
    grid-template-columns: 30px minmax(0, 1fr) 16px;
    align-items: center;
    gap: 3px 11px;
    width: 100%;
    height: auto;
    text-align: start;
    border-radius: inherit;
    padding: 12px 14px;
    white-space: normal;
    color: inherit;
    background: transparent;
  }
  .report-toggle.k:hover { background: color-mix(in srgb, currentColor 4%, transparent); }
  .mark {
    grid-row: 1 / 3;
    position: relative;
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 50%;
    background: color-mix(in srgb, var(--color-blue) 9%, transparent);
  }
  .badge {
    display: grid;
    place-items: center;
    position: absolute;
    right: -4px;
    bottom: -3px;
    width: 17px;
    height: 17px;
    background: var(--tone);
    color: var(--color-raise);
    border: 2px solid var(--color-raise);
    border-radius: 50%;
  }
  .who { display: flex; align-items: baseline; flex-wrap: wrap; gap: 3px 8px; font-size: 13px; line-height: 1.45; }
  .who b { font-weight: 620; overflow-wrap: anywhere; }
  .outcome { font-size: 12px; font-weight: 550; color: var(--tone); }
  .elapsed { margin-inline-start: auto; font-size: 12px; font-variant-numeric: tabular-nums; }
  .preview { grid-column: 2 / -1; font-size: 13.5px; line-height: 1.45; overflow-wrap: anywhere; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; overflow: hidden; }
  .chev, .elapsed, .job { color: var(--color-m1); }
  .chev { display: grid; place-items: center; }
  [aria-expanded=true] .chev { transform: rotate(180deg); }
  [aria-expanded=true] .mark { grid-row: 1; }
  .report-body { margin: 0 14px 0 55px; border-top: 1px solid var(--color-line); padding: 10px 0 12px; overflow-wrap: anywhere; font-size: 13px; }
  .job { font-size: 12px; margin-bottom: 5px; }
  .reason { color: var(--tone); }
  @container (max-width: 440px) {
    .report-toggle.k { padding: 11px; gap: 7px 9px; }
    .mark { grid-row: 1; }
    .preview { grid-column: 1 / -1; }
    .report-body { margin-inline: 11px; }
  }
</style>

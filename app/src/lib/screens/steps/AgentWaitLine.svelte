<script lang="ts">
  // r16-opencode: at the end of a working reply, what it waits on as its agent says (Shell.agentWait): OpenCode's
  // provider busy and tried again ("GLM-5.3-Flash is busy, trying again in 12 s (attempt 3)"), its own words for a
  // wait, or a long silence; with Stop, and Try another model (it stops the reply and opens the model menu). It goes
  // at the agent's next word. Never a silent "working" with no end.
  import { useApp } from '../../state/context';
  import { stepsCss, useStepsCss } from './css.svelte';
  import Icon from '../../ui/Icon.svelte';
  import { WOC } from '../../words-opencode';
  import { WS } from '../../words-steps';

  let { id }: { id: string } = $props();
  const app = useApp();
  useStepsCss();
  const s = $derived(app.shells.get(id));
  const w = $derived(s?.run === 'working' ? s.agentWait : undefined);
  const agent = $derived(app.agentName(s?.agentId));
  const model = $derived.by(() => {
    if (!w?.model) return agent;
    const m = app.agent(s?.agentId)?.models?.find((x) => x.id === w.model);
    return m?.name ?? w.model.split('/').pop() ?? w.model;
  });
  const retrying = $derived(!!w && (w.attempt !== undefined || w.nextAt !== undefined));
  const words = $derived(
    !w ? '' : retrying ? WOC.retry(model, w.nextAt === undefined ? undefined : w.nextAt - app.now, w.attempt) : w.message ? WOC.says(agent, w.message) : WOC.quiet(agent, app.now - w.since),
  );
  // The provider's own words under a retry, where they say more than the line does.
  const sub = $derived(retrying && w?.message && !words.toLowerCase().includes(w.message.toLowerCase()) ? w.message : '');

  async function another() {
    await app.stop(id);
    requestAnimationFrame(() => document.querySelector<HTMLElement>('.mdl.agm')?.click());
  }
</script>

{#if w && stepsCss.ready}
  <div class="twl q aw" role="status">
    <Icon name="clock" size={15} />
    <span class="wlw"><span class="awt">{words}</span>{#if sub}<span class="aws">{sub}</span>{/if}</span>
    <span class="awk">
      <button class="lk red k" onclick={() => void app.stop(id)}>{WS.stop}</button>
      <button class="lk k" data-tip={WOC.tryModelTip} onclick={another}>{WOC.tryModel}</button>
    </span>
  </div>
{/if}

<style>
  .aw {
    flex-wrap: wrap;
    row-gap: 4px;
  }
  /* The words keep at least this much of the line; where the keys do not fit beside them, they go under. */
  .twl.q.aw .wlw {
    display: flex;
    flex-direction: column;
    gap: 2px;
    flex: 1 1 18em;
    min-width: 0;
  }
  .awt {
    overflow-wrap: anywhere;
  }
  .aws {
    font-size: 12px;
    color: var(--color-m1);
    overflow-wrap: anywhere;
  }
  .awk {
    display: flex;
    gap: 12px;
    flex: none;
    margin-left: auto;
  }
</style>

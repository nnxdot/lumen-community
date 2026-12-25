<script lang="ts">
  // A thread's usage (PANELS-38, AGENTS-14): how full the agent's context is, what the thread cost in its whole life,
  // today and this month, its tokens by kind, about what its next reply costs, by model, and its agent's session to
  // copy. A dialog on a computer; a sheet on a phone and the Fold (on the Fold's right page). Opened from the thread's
  // menu and the command menu. Asked for when it opens and again when the engine counts a reply.
  import { Dialog } from 'bits-ui';
  import DialogHead from '../../ui/DialogHead.svelte';
  import { useApp } from '../../state/context';
  import AgentIcon from '../../ui/AgentIcon.svelte';
  import Icon from '../../ui/Icon.svelte';
  import ThreadActions from '../../continuity/ThreadActions.svelte';
  import ContextControls from '../compose/ContextControls.svelte';
  import { contextTitle, threadContext } from '../compose/context-controls';
  import PSheet from '../compose/PSheet.svelte';
  import type * as P from '../../protocol/types';
  import { WSP, tok, usd } from './words-spend';
  import { modelName as shownName, tidyId } from '../../model-name';

  const app = useApp();
  const sp = app.spend;
  const id = $derived(sp.usageOf);
  const s = $derived(id ? app.shells.get(id) : undefined);
  const context = $derived(threadContext(app, s));
  const spend = $derived(app.has('spend'));
  const title = $derived(context ? contextTitle(spend) : WSP.usageTitle);
  let t = $state.raw<P.ThreadSpend | undefined>(undefined);
  $effect(() => {
    void sp.rev;
    const at = id;
    if (!at || !spend) return;
    void sp.thread(at).then((x) => {
      if (sp.usageOf === at) t = x;
    });
  });
  const touch = $derived(app.layout !== 'computer');
  const agent = $derived(app.agentName(s?.agentId));
  const c = $derived(s?.context && s.context.size > 0 ? s.context : null);
  const share = $derived(c ? Math.min(1, c.used / c.size) : 0);
  const pct = $derived(Math.round(share * 100));
  const tone = $derived(share >= 0.85 ? 'low' : share >= 0.6 ? 'mid' : 'ok');
  const money = $derived(!!t && (t.all.usd > 0 || t.all.priced > 0));
  // r12-settings: a model by its own name (model-name.ts), never its id.
  const nameOf = (id: string) => {
    for (const a of app.agents) {
      const m = a.models.find((x) => x.id === id);
      if (m) return shownName(m);
    }
    return tidyId(id);
  };
  const model = $derived.by(() => {
    if (!s?.model) return '';
    return nameOf(s.model);
  });
  let open = $state(true);
  let agentExpanded = $state(false);
  let done: HTMLButtonElement | undefined = $state();
  function close() {
    sp.usageOf = null;
  }
  async function copy() {
    if (!t?.session) return;
    try {
      await navigator.clipboard.writeText(t.session);
      app.say(WSP.copied);
    } catch (e) {
      app.fail(e);
    }
  }
  function spending() {
    close();
    app.setNav('spend');
  }
  const from = $derived(touch ? (document.querySelector<HTMLElement>('.fd .half.r') ?? undefined) : undefined);
  const cost = (x: P.SpendSum) => (x.usd > 0 ? usd(x.usd) : x.replies ? WSP.tokensOnly(x.input + x.output + x.cacheRead + x.cacheWrite) : usd(0));
</script>

{#snippet body()}
  <div class="tu" class:sptouch={touch}>
    {#snippet agentLabel()}
      <AgentIcon agentId={s?.agentId} size={15} /><span class="ell">{agent}{model ? ` · ${model}` : ''}</span>
    {/snippet}
    {#if id && app.sel === id && !app.guest && !s?.sideOf}
      {#key id}
        <details class="tu-agent" bind:open={agentExpanded}>
          <summary class="tuwho">{@render agentLabel()}<Icon name="chevron-down" size={14} /></summary>
          {#if agentExpanded}<ThreadActions threadId={id} />{/if}
        </details>
      {/key}
    {:else}
      <p class="tuwho">{@render agentLabel()}</p>
    {/if}
    <section class="tusec" aria-label={WSP.context}>
      <h4>{WSP.context}</h4>
      {#if c}
        <div class="tuctx">
          <b class="num mtx-{tone === 'ok' ? 'n' : tone}">{WSP.contextFull(pct)}</b>
          <span class="num">{WSP.contextOf(c.used, c.size)}</span>
        </div>
        <span class="tubar" role="meter" aria-valuemin={0} aria-valuemax={100} aria-valuenow={pct} aria-label={WSP.contextFull(pct)}><b class="mt-{tone}" style:transform="scaleX({share})"></b></span>
        {#if share >= 0.85 && !context}<p class="tunote">{WSP.contextLow}</p>{/if}
      {:else}
        <p class="tunote">{WSP.contextNone(agent)}</p>
      {/if}
      {#if context && s}
        {#key [s.id, s.agentId].join('/')}
          <ContextControls id={s.id} agent={context} {close} />
        {/key}
      {/if}
    </section>
    {#if spend && !t}
      <p class="tunote">{WSP.loading}</p>
    {:else if spend && t && !t.all.replies}
      <p class="tunote">{WSP.noUsage}</p>
    {:else if spend && t}
      <section class="tusec" aria-label={WSP.cost}>
        <h4>{WSP.cost}</h4>
        <dl class="tufig">
          <div><dt>{WSP.thisThread}</dt><dd class="num">{cost(t.all)}</dd></div>
          <div><dt>{WSP.today}</dt><dd class="num">{cost(t.today)}</dd></div>
          <div><dt>{WSP.monthThread(Date.now())}</dt><dd class="num">{cost(t.month)}</dd></div>
        </dl>
        {#if !money}<p class="tunote">{WSP.noCost(agent)}</p>{/if}
        {#if t.estimate}<p class="tunote est"><Icon name="clock" size={13} />{WSP.nextReply}: {WSP.estimate(t.estimate.usd, t.estimate.samples, t.estimate.from === 'thread')}</p>{/if}
      </section>
      <section class="tusec" aria-label={WSP.tokensTitle}>
        <h4>{WSP.tokensTitle}<span class="tusub">{WSP.repliesCounted(t.all.replies)}{t.first ? `, ${WSP.since(t.first)}` : ''}</span></h4>
        <dl class="tukv num">
          <dt>{WSP.input}</dt><dd>{tok(t.all.input)}</dd>
          <dt>{WSP.cacheRead}</dt><dd>{tok(t.all.cacheRead)}</dd>
          <dt>{WSP.cacheWrite}</dt><dd>{tok(t.all.cacheWrite)}</dd>
          <dt>{WSP.output}</dt><dd>{tok(t.all.output)}</dd>
        </dl>
        {#if t.models.length > 1}
          <dl class="tukv">
            {#each t.models as m (m.key)}<dt class="ell">{m.key ? nameOf(m.key) : WSP.noModel}</dt><dd class="num">{m.usd > 0 ? usd(m.usd) : WSP.tokensOnly(m.input + m.output + m.cacheRead + m.cacheWrite)}</dd>{/each}
          </dl>
        {/if}
      </section>
      {#if t.session}
        <section class="tusec tusess" aria-label={WSP.session}>
          <h4>{WSP.session}</h4>
          <div class="tusid"><code class="ell">{t.session}</code><button class="btn out sm k" onclick={copy}><Icon name="copy" size={14} />{WSP.copy}</button></div>
        </section>
      {/if}
    {/if}
    <div class="row tukeys">
      {#if app.has('spend')}<button class="btn out k" onclick={spending}><Icon name="chart-no-axes-column" size={15} />{WSP.openSpending}</button>{/if}
      {#if !touch}<span class="sp"></span><button class="btn pri k" bind:this={done} onclick={close}>{WSP.done}</button>{/if}
    </div>
  </div>
{/snippet}

{#if id && s}
  {#if touch}
    <PSheet title={s.title || title} {from} onClose={close}>{@render body()}</PSheet>
  {:else}
    <Dialog.Root bind:open onOpenChange={(o) => !o && close()}>
      <Dialog.Portal>
        <Dialog.Overlay class="scrim" />
        <Dialog.Content class="dialog ask tudlg" aria-describedby={undefined} onOpenAutoFocus={(e) => { e.preventDefault(); done?.focus({ preventScroll: true }); }}>
          <DialogHead {title} />
          <p class="tutitle ell bidi">{s.title || WSP.untitled}</p>
          {@render body()}
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  {/if}
{/if}

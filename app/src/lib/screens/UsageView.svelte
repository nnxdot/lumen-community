<script lang="ts">
  import ResetTickets from './ResetTickets.svelte';
  import { watchTickets } from '../state/usage.svelte';
  import { visibleInterval } from '../ui/visible-interval';
  import RefreshGlyph from '../ui/RefreshGlyph.svelte';
  // Usage, the full view. Round 22 (lane usage, drawing r22-usage U1, Sam's pick): one compact block per agent and
  // account, tightest first. A block has the name, the account's plan and its tightest figure on the right; then its
  // windows as small meters on one line ("5 h ▬ 18%  Week ▬ 62%  Opus ▬ 40%"), each group of models (Antigravity's)
  // on a line of its own; then one line of resets that says equal times once. Signed out comes first, with Sign in. An
  // API-key account is one line (today's dollars only where the app already holds them). Agents with nothing to show
  // fold into "N not used yet". Left / Used stays; at the foot when the figures were read and Read again. Usage carries
  // no computer, so there is no computer chip: it is the connected engine's. Inside the computer's pop-over
  // (UsagePop) and the phone's and the Fold's sheet.
  // Round 26 (Sam's 37, drawing r26-notes/8-bars-usage.html): each limit is one row with its bar, its number and its
  // own reset (LimitRows, the same rows as Spending's Limits); a group of models has its rows under its name. The
  // figure beside the name goes, as the drawing has it: every row says its own.
  import { useApp } from '../state/context';
  import AgentIcon from '../ui/AgentIcon.svelte';
  import Icon from '../ui/Icon.svelte';
  import LimitRows from './spend/LimitRows.svelte';
  import { WUV } from '../words-usage-view';
  import { SHOWN } from '../usage';
  import { u1 } from '../usage-u1';
  import { closeUsage, usagePop, usageRows } from '../state/usage.svelte';
  import { openAgentSettings } from '../state/cards-req.svelte';
  import { agentColour } from '../agent-colour';
  import UsageFilter from './UsageFilter.svelte';
  import AddonMeters from '../addons/screens/AddonMeters.svelte';

  let { sheet = false, titleId }: { sheet?: boolean; titleId?: string } = $props();
  const app = useApp();
  $effect(() => watchTickets(app));
  const shown = $derived(usagePop.shown);
  const used = $derived(shown === 'used');
  function pick(v: 'left' | 'used') {
    usagePop.shown = v;
    try {
      if (v === 'left') localStorage.removeItem(SHOWN);
      else localStorage.setItem(SHOWN, v);
    } catch {
      /* kept for this session only */
    }
  }
  function switchMode(event: KeyboardEvent) {
    if (!['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End'].includes(event.key)) return;
    event.preventDefault();
    const next = event.key === 'Home' ? 'left' : event.key === 'End' ? 'used' : used ? 'left' : 'used';
    pick(next);
    (event.currentTarget as HTMLElement).querySelectorAll('button')[next === 'left' ? 0 : 1]?.focus();
  }
  // Keep countdowns current while idle without refreshing on every working second.
  let minute = $state(Date.now());
  $effect(() => visibleInterval(() => { minute = Date.now(); }, 60_000));
  const now = $derived.by(() => {
    void app.usage;
    void minute;
    return Date.now();
  });
  const accounts = $derived(usageRows(app));
  const view = $derived(
    u1(
      accounts.visible,
      (id) => {
        const a = app.agent(id);
        return a && { id, name: app.agentName(id), installed: a.installed, plan: a.plan, signedOut: a.problem === 'not-signed-in', apiKey: !!a.apiKey };
      },
      now,
    ),
  );
  const usageOf = (id: string) => app.usage.find((u) => u.agentId === id);
  const lastRead = $derived(accounts.eligible.reduce((at, u) => Math.max(at, u.readAt ?? 0), 0));
  const foot = $derived(WUV.read(lastRead || undefined, now) ?? WUV.neverRead);
  let folded = $state(true);
  let reading = $state(false);
  async function again() {
    if (reading) return;
    reading = true;
    try {
      await app.engine.usageRefresh();
    } catch (e) {
      app.fail(e);
    } finally {
      reading = false;
    }
  }
  function signIn(id: string) {
    closeUsage();
    openAgentSettings(app, id, 'signIn');
  }
</script>

<div class="uv" class:insheet={sheet}>
  <div class="uvh">
    {#if !sheet}<h2 id={titleId}>{WUV.title}</h2>{/if}
    <div class="uvseg" role="radiogroup" aria-label={WUV.shown} tabindex="-1" onkeydown={switchMode}>
      <button class="k" class:on={shown === 'left'} role="radio" tabindex={used ? -1 : 0} aria-checked={shown === 'left'} onclick={() => pick('left')}>{WUV.showLeft}</button>
      <button class="k" class:on={shown === 'used'} role="radio" tabindex={used ? 0 : -1} aria-checked={shown === 'used'} onclick={() => pick('used')}>{WUV.showUsed}</button>
    </div>
  </div>
  <UsageFilter />
  <!-- Left or Used redraws the figures: a change of view, not of a count, so nothing rolls. -->
  <div class="uvb">
    {#key shown}
    {#if accounts.allHidden}<p class="uvempty">Subscriptions appear here when they report usage.</p>{/if}
    {#each view.blocks as b (b.id)}
      <section class="uva" aria-label={b.name} style:--agent-meter={agentColour(b.id)}>
        <div class="uvn">
          <AgentIcon agentId={b.id} size={19} /><b>{b.name}</b>
          {#if b.kind === 'limits'}
            <span class="uvac ell">{b.acct ?? ''}</span>
            {#if b.readAt && view.readAt - b.readAt >= 3_600_000}<span class="uvr">{WUV.readShort(b.readAt, now)}</span>{/if}
          {:else}
            <span class="uvac ell">{b.acct ?? ''}</span>
            <span class="uvout">{WUV.signedOut}</span>
            <button class="uvact k" onclick={() => signIn(b.id)}>{WUV.signIn}</button>
          {/if}
        </div>
        {#if b.kind === 'limits'}
          {@const u = usageOf(b.id)}
          {#if u}<div class="uvrows"><LimitRows usage={u} {used} {now} long /></div>{#if u.resetTickets}<ResetTickets usage={u} />{/if}{/if}
        {/if}
      </section>
    {/each}
    {#if view.unused.length}
      <button class="uvfold k" aria-expanded={!folded} aria-label={WUV.notUsedOpen} onclick={() => (folded = !folded)}>
        <span class="uvics" aria-hidden="true">{#each view.unused.slice(0, 5) as a (a.id)}<AgentIcon agentId={a.id} size={13} />{/each}</span>
        <span class="uvfn">{WUV.notUsed(view.unused.length)}</span>
        {#if folded}<span class="uvfl ell">· {view.unused.map((a) => a.name).join(', ')}</span>{/if}
        <Icon name={folded ? 'chevron-down' : 'chevron-up'} size={13} class="uvch" />
      </button>
      {#if !folded}
        {#each view.unused as a (a.id)}
          <div class="uvun"><AgentIcon agentId={a.id} size={13} /><span class="ell">{a.name}</span><span class="uvx">{WUV.firstRun}</span></div>
        {/each}
      {/if}
    {/if}
    <AddonMeters mode="view" />
    {/key}
  </div>
  <div class="uvf">
    <span class="ell">{foot}</span>
    <button class="ib sm k" aria-label={WUV.readAgain} data-tip={WUV.readAgain} aria-busy={reading} aria-disabled={reading} onclick={again}><RefreshGlyph busy={reading} /></button>
  </div>
</div>

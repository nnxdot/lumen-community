<script lang="ts">
  // Round 13 (Sam's 9): the agents' plan limits as their agents report them; every agent that has said none yet is
  // folded into one line with its mark. Round 26 (Sam's 28 and 37): each limit's own reset (LimitRows).
  // Round 28 (Sam's 110, way A of r28-notes/25-spending.html, "The limits part, on its own"): one row per agent, with
  // only the limit that will stop it first (its window with the least left): its label, its bar, what is left and its
  // reset; red only when it is nearly out (the meter's tones). Pressing a row opens all its limits under it, each with
  // its own reset (the usage pop-up's rows). Agents that haven't reported limits, and those that report none, share one
  // quiet line. The Left / Used switch left the page: it stays in the usage pop-up, and its choice is honoured here.
  import { useApp } from '../../state/context';
  import AgentIcon from '../../ui/AgentIcon.svelte';
  import Icon from '../../ui/Icon.svelte';
  import { inUsage, tightest, usageKind, windowsOf } from '../../usage';
  import { usagePop } from '../../state/usage.svelte';
  import { meterTone } from '../../words';
  import { resetOf, rowLabel } from '../../words-r26-usage';
  import { WR28 } from './words-r28-spending';
  import LimitRows from './LimitRows.svelte';

  let { touch = false }: { touch?: boolean } = $props();
  const app = useApp();
  const used = $derived(usagePop.shown === 'used');
  const agents = $derived(app.agents.filter((a) => a.installed && !!usageOf(a.id) && inUsage(usageOf(a.id)!, a)));
  const usageOf = (id: string) => app.usage.find((u) => u.agentId === id);
  const rows = $derived(
    agents
      .map((a) => {
        const u = usageOf(a.id);
        const t = tightest(u);
        if (!u || !t) return null;
        return { a, u, w: t.window, left: t.left, label: rowLabel(t.window), reset: resetOf(t.window, t.left, app.now, u.readAt ?? undefined), tone: meterTone(t.left), many: windowsOf(u).length > 1 };
      })
      .filter((x) => !!x),
  );
  const notYet = $derived(agents.filter((a) => !windowsOf(usageOf(a.id)).length && (!usageOf(a.id) || usageKind(usageOf(a.id)!) === 'first-run')));
  const noLimit = $derived(agents.filter((a) => !windowsOf(usageOf(a.id)).length && usageOf(a.id) && usageKind(usageOf(a.id)!) === 'none'));
  const quiet = $derived([...notYet, ...noLimit]);
  const n = (left: number) => (used ? 100 - left : left);
  let open = $state<string | null>(null);
</script>

<section class="s28card s28lim" class:touch aria-label={WR28.limits}>
  <div class="s28h">
    <h3>{WR28.limits}</h3>
    {#if rows.length}<span class="s28note ell">{WR28.firstStop}</span>{/if}
  </div>
  {#each rows as x (x.a.id)}
    {@const name = app.agentName(x.a.id)}
    <!-- An agent with one limit has nothing more to open: its row is no key. -->
    <svelte:element
      this={x.many ? 'button' : 'div'}
      class="s28lr {x.many ? 'k inset-row' : 'one'}"
      class:op={open === x.a.id}
      aria-expanded={x.many ? open === x.a.id : undefined}
      title={x.many ? WR28.allLimits(name) : undefined}
      role={x.many ? undefined : 'group'}
      onclick={x.many ? () => (open = open === x.a.id ? null : x.a.id) : undefined}
    >
      <span class="s28li"><AgentIcon agentId={x.a.id} size={15} /></span>
      <span class="s28ln ell">{name}</span>
      <span class="s28ll ell">{x.label}</span>
      <span class="s28lb" role="meter" aria-valuemin={0} aria-valuemax={100} aria-valuenow={n(x.left)} aria-label="{name}, {x.label}: {WR28.pct(n(x.left), used)}"><b class="mt-{x.tone}" style:transform="scaleX({n(x.left) / 100})"></b></span>
      <span class="s28lp num t-{x.tone}">{WR28.pct(n(x.left), used)}</span>
      <span class="s28lt ell">{x.reset ?? ''}</span>
      <span class="s28lc" aria-hidden="true">{#if x.many}<Icon name={open === x.a.id ? 'chevron-up' : 'chevron-down'} size={13} />{/if}</span>
    </svelte:element>
    {#if open === x.a.id}
      <div class="s28ld"><LimitRows usage={x.u} {used} now={app.now} stack={touch} long /></div>
    {/if}
  {/each}
  {#if quiet.length}
    <p class="s28lno" class:solo={!rows.length}>
      <span class="s28lmk" aria-hidden="true">{#each quiet.slice(0, 4) as a (a.id)}<span><AgentIcon agentId={a.id} size={13} /></span>{/each}</span>
      <span>
        {#if notYet.length}{WR28.notYet(notYet.map((a) => app.agentName(a.id)))}{/if}
        {#if noLimit.length}{WR28.noLimits(noLimit.map((a) => app.agentName(a.id)))}{/if}
      </span>
    </p>
  {/if}
</section>

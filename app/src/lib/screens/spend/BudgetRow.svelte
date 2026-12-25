<script lang="ts">
  // Round 28, lane spending (Sam's 115, "can we not make the budget options in Settings also open popups"): one
  // budget set in place in Settings → Spending, with no pop-up: what it covers (all agents, or a project), its spend
  // this month and a bar, and its own amount field with a Set or Save key at its right. The bar is the budget's (in
  // the accent, amber past 80%, red at the limit) where one is set; with none, a quiet bar of what it spent beside the
  // others. Saved as BudgetEdit saved it (`spend.budget`, so every device sees it): Enter or the key saves, Escape puts
  // the field back, an empty field takes the budget off (the key says Remove), and anything that is not an amount
  // says so under the row and saves nothing (Lumen's rule). In dollars or in tokens by the list's own switch.
  import type * as P from '../../protocol/types';
  import { untrack } from 'svelte';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import ProjectIcon from '../../ui/ProjectIcon.svelte';
  import { WSP, tok, usd } from './words-spend';
  import { WSP2 } from './words-spend-more';
  import { WR28 } from './words-r28-spending';
  import { parseDollars, parseTokens } from './amount';
  import { budgetBar } from './spend-pane';
  import type { SpendUnit } from './unit.svelte';
  import { tokenText } from './budget-text';

  let {
    projectId,
    project,
    name,
    budget,
    spentUsd,
    spentTokens,
    unit,
    share = 0,
    touch = false,
  }: { projectId?: string; project?: P.Project; name: string; budget?: P.Budget; spentUsd: number; spentTokens: number; unit: SpendUnit; share?: number; touch?: boolean } = $props();
  const app = useApp();
  const sp = app.spend;
  const same = $derived(!!budget && (budget.unit === 'tokens') === (unit === 'tokens'));
  // What the field holds when nothing is typed: the budget in the list's unit, or nothing.
  const savedText = $derived(!budget || !same ? '' : unit === 'tokens' ? tokenText(budget.tokens ?? 0) : String(budget.usd));
  // svelte-ignore state_referenced_locally
  let text = $state(savedText);
  // svelte-ignore state_referenced_locally
  let base = savedText;
  // When the saved budget changes (here, or on another device), the field follows it unless she is typing.
  $effect(() => {
    const s = savedText;
    untrack(() => {
      if (text === base) text = s;
      base = s;
    });
  });
  const parsed = $derived(unit === 'tokens' ? parseTokens(text) : parseDollars(text));
  const value = $derived(parsed.kind !== 'ok' ? 0 : 'tokens' in parsed ? parsed.tokens : parsed.usd);
  const savedValue = $derived(!budget || !same ? 0 : unit === 'tokens' ? (budget.tokens ?? 0) : budget.usd);
  // What the key does: set or save an amount, take the budget off, or nothing.
  const act = $derived<'set' | 'save' | 'remove' | null>(
    parsed.kind === 'ok' ? (value === savedValue ? null : budget ? 'save' : 'set') : parsed.kind === 'empty' && budget && (same ? text !== savedText : false) ? 'remove' : null,
  );
  const bad = $derived(parsed.kind === 'bad' ? (unit === 'tokens' ? WSP2.notTokens : WSP.notNumber) : parsed.kind === 'big' ? (unit === 'tokens' ? WSP2.tooManyTokens : WSP.tooMuch) : '');
  const bar = $derived(budget ? budgetBar(budget) : null);
  const spent = (tokens: boolean, x: number) => (tokens ? WR28.tok(x) : usd(x));
  const line = $derived.by(() => {
    if (bar) {
      const t = `${WR28.spentOf(bar.tokens ? tok(bar.used) : usd(bar.used), bar.tokens ? WR28.tok(bar.of) : usd(bar.of))}`;
      return bar.tone === 'over' ? `${t} · ${WR28.reached}` : bar.tone === 'warn' ? `${t} · ${WR28.pastWarn}` : t;
    }
    const x = unit === 'tokens' || spentUsd <= 0 ? spentTokens : spentUsd;
    if (x <= 0) return WR28.nothingThisMonth;
    return WR28.spentThisMonth(spent(unit === 'tokens' || spentUsd <= 0, x));
  });
  // The placeholder: a budget kept in the other unit, or none.
  const hint = $derived(budget && !same ? WR28.nowIs(budget.unit === 'tokens' ? WR28.tok(budget.tokens ?? 0) : usd(budget.usd)) : WR28.none);
  let saving = $state(false);
  async function save() {
    if (!act || saving) return;
    saving = true;
    try {
      const off = act === 'remove';
      if (unit === 'tokens') await sp.setBudget(projectId, 0, off ? 0 : value);
      else await sp.setBudget(projectId, off ? 0 : value);
      app.say(off ? WR28.gone : WR28.saved);
    } catch (err) {
      app.fail(err);
    } finally {
      saving = false;
    }
  }
  function submit(e: SubmitEvent) {
    e.preventDefault();
    void save();
  }
  function keydown(e: KeyboardEvent) {
    if (e.key !== 'Escape' || text === savedText) return;
    e.preventDefault();
    e.stopPropagation();
    text = savedText;
  }
  const id = $props.id();
</script>

<form class="s28bud" class:touch class:over={budget?.level === 'over'} onsubmit={submit} aria-label={WR28.amountOf(name)}>
  <span class="s28bui">{#if projectId}<ProjectIcon {project} size={touch ? 22 : 18} />{:else}<Icon name="layout-grid" size={16} />{/if}</span>
  <span class="s28bum">
    <b class="ell bidi">{name}</b>
    <span class="s28bub" role="meter" aria-valuemin={0} aria-valuemax={100} aria-valuenow={bar ? bar.pct : Math.round(share * 100)} aria-label="{name}: {line}">
      {#if bar}<b class="t-{bar.tone}" style:transform="scaleX({bar.share})"></b>{:else if share > 0}<b class="quiet" style:transform="scaleX({share})"></b>{/if}
    </span>
    <span class="s28bus num t-{bar?.tone ?? 'none'}">{line}</span>
  </span>
  <label class="s28buf" class:tok={unit === 'tokens'}>
    <span class="sr">{WR28.amountOf(name)}</span>
    {#if unit === 'usd'}<span class="s28bucur" aria-hidden="true">$</span>{/if}
    <input
      class="field num"
      type="text"
      inputmode={unit === 'tokens' ? 'text' : 'decimal'}
      autocomplete="off"
      enterkeyhint="done"
      placeholder={hint}
      bind:value={text}
      aria-invalid={!!bad}
      aria-describedby={bad ? `${id}-err` : undefined}
      onkeydown={keydown}
    />
  </label>
  <button type="submit" class="btn sm k s28bukey" class:pri={act === 'set' || act === 'save'} class:out={act === 'remove' || !act} class:red={act === 'remove'} class:idle={!act} disabled={!act || saving} aria-hidden={!act ? 'true' : undefined} tabindex={act ? undefined : -1}>
    {act === 'remove' ? WR28.remove : act === 'save' ? WR28.save : WR28.set}
  </button>
  {#if bad}<p class="s28buerr" id="{id}-err" role="alert">{bad}</p>{/if}
</form>

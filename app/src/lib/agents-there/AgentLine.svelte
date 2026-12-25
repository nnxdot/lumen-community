<script lang="ts">
  // R22 (drawing r22-agents p1): one agent of the chosen computer. Its mark, its name and state; under it its plan or
  // account ("Claude Max", "API key in ANTHROPIC_API_KEY", "Through ACP · gemini --acp", signed out and its command);
  // one key (Update, Sign in…, "Update on its website", or the running job's line); the limit left (this computer's,
  // which the app reads); its version last (r24-usage), with "→ newer" in the accent where one exists; then › to its
  // page. Another
  // account of one program says "with Claude Code": one update covers it.
  import { useApp } from '../state/context';
  import AgentPic from '../ui/AgentPic.svelte';
  import BotLabel from '../ui/BotLabel.svelte';
  import Icon from '../ui/Icon.svelte';
  import type { Agent } from '../protocol/types';
  import AgentState from '../screens/settings/AgentState.svelte';
  import AgentLeft from '../screens/settings/AgentLeft.svelte';
  import { leftOf } from '../screens/settings/left';
  import { agentJobs, agentFix } from '../state/agent-jobs.svelte';
  import { openLink } from '../state/link';
  import { SITES, WM } from '../screens/settings/words-missing';
  import { WA } from '../screens/settings/words-setup';
  import { WAV } from './words-agentsview';
  import { newer, onWebsite, updatable } from './rules';
  import { applyUpdate } from './store.svelte';
  import { useOn } from './on';
  import './agentsview-r26.css';

  let { agent: a, all, cached = false, onOpen }: { agent: Agent; all: Agent[]; cached?: boolean; onOpen: () => void } = $props();
  const app = useApp();
  const on = useOn(app);
  const touch = $derived(app.layout !== 'computer');
  const job = $derived(agentJobs.get(on.key(a.id)));
  const working = $derived(job?.state === 'working');
  const base = $derived(a.base ? all.find((x) => x.id === a.base) : undefined);
  const to = $derived(newer(base ?? a));
  const acp = $derived(!a.bot && ((a.base ?? a.id) === 'devin' || a.id.startsWith('acp:')));
  const signs = $derived(['claude', 'codex', 'cursor', 'muse', 'devin'].includes(a.base ?? a.id));
  const left = $derived(on.machineId ? null : leftOf(app.usage, a.id));
  const ready = $derived(a.installed && !a.problem && !a.checking);
  const sub = $derived.by(() => {
    if (a.problem === 'not-signed-in' && a.signedOutAt) return `${WA.stoppedPhone(new Date(a.signedOutAt).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' }))}${a.signIn ? ` · ${WA.orRun} ${a.signIn}` : ''}`;
    const parts: string[] = [];
    if (a.installed && !a.checking && a.problem !== 'not-signed-in' && a.plan) parts.push(a.plan);
    else if (a.apiKey) parts.push(`${WAV.apiKey} ${a.apiKey.name}`);
    if (acp) parts.push(WM.throughAcp);
    if (a.bot && !parts.length) parts.push(WAV.botSub);
    return parts.join(' · ');
  });
  const site = $derived(SITES[a.base ?? a.id] ?? '');
  const keyKind = $derived.by((): 'update' | 'signin' | 'site' | 'with' | null => {
    if (cached || working) return null;
    if (base && to) return 'with';
    if (updatable(a)) return 'update';
    if (onWebsite(a) && site) return 'site';
    if (a.installed && a.problem === 'not-signed-in' && signs) return 'signin';
    if (a.problem === 'too-old') return 'update';
    return null;
  });
  const last = $derived.by(() => {
    if (!job) return '';
    const s = job.steps.find((x) => x.state === 'working') ?? job.steps[0];
    return s?.output?.[s.output.length - 1] ?? s?.title ?? '';
  });
</script>

<!-- Round 26 (Sam's 27, "fix how sign in version and usage look here"): every row has the same columns, so they line
     up down the list: the agent (its mark, name, state, and its plan or "Through ACP" under it); what is left (one bar
     with its number and window, the lowest of its limits), or Sign in… in its place, since a signed-out agent has no
     usage, or the job running now; the version in the quiet colour, with its update under it; then ›. A column with
     nothing in it keeps its width. A narrow list (a short window, a phone, the Fold) stacks them in the same order:
     the agent, then what is left at the left and the version at the right under it (agentsview-r26.css). -->
<div class="avl" class:off={!a.installed} class:phone={touch} class:stale={cached} class:has-up={!working && (keyKind === 'update' || keyKind === 'site' || keyKind === 'with')} data-agent={a.id}>
  <button class="avl-hit k" aria-label={WAV.open(a.name)} onclick={onOpen}></button>
  <span class="avl-mk" aria-hidden="true"><AgentPic agentId={a.id} size={touch ? 22 : 18} face="conv" /></span>
  <span class="avl-w">
    <span class="avl-n"><b class="ell bidi">{a.name}</b>{#if a.bot}<BotLabel />{/if}{#if !cached}<AgentState agent={a} />{/if}</span>
    {#if sub}<span class="avl-s ell">{sub}</span>{/if}
  </span>
  <span class="avl-left">{#if working && job}<span class="avl-run"><Icon name="loader-circle" size={14} /><span class="ell mono">{last || WA.rowWorking[job.kind]}</span></span>{:else if keyKind === 'signin'}<button class="btn out sm k avl-sign" aria-label={`${WAV.signIn}, ${a.name}`} onclick={() => (agentFix.open = { agentId: a.id, kind: 'signIn', ...(on.machineId ? { machineId: on.machineId } : {}) })}>{WAV.signIn}</button>{:else if ready && left !== null}<AgentLeft agentId={a.id} bar lowest />{/if}</span>
  <span class="avl-ver">{#if a.version}<span class="num avl-vn ell" data-tip={to ? `${a.version} → ${to}` : a.version.length > 14 ? a.version : undefined}>{a.version}</span>{/if}{#if keyKind === 'update'}<button class="lk k avl-up" aria-label={`${to ? WAV.updateTo(to) : WAV.update}, ${a.name}`} onclick={() => (a.problem === 'too-old' && !updatable(a) ? (agentFix.open = { agentId: a.id, kind: 'update', ...(on.machineId ? { machineId: on.machineId } : {}) }) : void applyUpdate(app, { key: '', machineId: on.machineId ?? '', kind: 'agent', agentId: a.id, name: a.name }))}><span class="ell">{to ? WAV.updateTo(to) : WAV.update}</span></button>{:else if keyKind === 'site'}<button class="lk k avl-up" aria-label={`${WAV.onWebsite}, ${a.name}`} data-tip={WAV.onWebsiteTip(a.name)} onclick={() => openLink(site)}><span class="ell">{WAV.onWebsite}</span><Icon name="external-link" size={12} /></button>{:else if keyKind === 'with' && base}<span class="avl-with ell" data-tip={WAV.withBaseTip(base.name)}>{WAV.withBase(base.name)}</span>{/if}</span>
  <span class="avl-chev" aria-hidden="true"><Icon name="chevron-right" size={16} /></span>
</div>

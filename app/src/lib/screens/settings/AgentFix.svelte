<script lang="ts">
  // What an agent's row in Settings, Agents offers to get it going (AGENTSETUP.md): Install… for one that is not on the
  // computer (and Choose its program… where Lumen did not find it by itself), Sign in… for one that is signed out (its
  // own command still beside it, for a terminal), Update… for one too old, and, while one of these runs, its step and
  // last line with Show. AGENTS-06: an agent whose sign-in stopped working says when, above its Sign in.
  import './icons-setup';
  // setup.css comes with Settings' parts (Parts.svelte).
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import type { Agent } from '../../protocol/types';
  import { agentFix, agentJobs, type FixKind } from '../../state/agent-jobs.svelte';
  import { W } from '../../words';
  import { WA } from './words-setup';
  import { useOn } from '../../agents-there/on';

  let { agent: a, place = 'body' }: { agent: Agent; place?: 'body' | 'more' } = $props();
  const app = useApp();
  const on = useOn(app);
  const touch = $derived(app.layout !== 'computer');
  // The agents this computer's engine installs and signs in; an ACP agent and the demo agent are added by hand.
  // r16-devin: Devin and Pi too (the engine's tables have them; their Update was missing). One that isn't installed
  // says so, with Install…, in AgentMissing.svelte, beside this in its row.
  const known = $derived(['claude', 'codex', 'cursor', 'opencode', 'antigravity', 'muse', 'devin', 'pi'].includes(a.base ?? a.id));
  // AGENTS-29: an ACP agent's install (uv) shows while it runs, as the others' do.
  const acp = $derived(a.id.startsWith('acp:'));
  // Sign-ins Lumen runs; OpenCode's and Antigravity's want their own screen (their command row stays).
  const signs = $derived(['claude', 'codex', 'cursor', 'muse', 'devin'].includes(a.base ?? a.id));
  const job = $derived(agentJobs.get(on.key(a.id)));
  const working = $derived(job?.state === 'working');
  const at = $derived(job ? job.steps.findIndex((s) => s.state === 'working') : -1);
  const last = $derived.by(() => {
    if (!job) return '';
    const s = job.steps[at >= 0 ? at : 0];
    return s?.output?.[s.output.length - 1] ?? s?.title ?? '';
  });
  const computer = $derived(on.name || (app.machines.find((m) => m.self)?.name ?? app.machineName));
  const open = (kind: FixKind) => (agentFix.open = { agentId: a.id, kind, ...(on.machineId ? { machineId: on.machineId } : {}) });
  const when = (t: number) => new Date(t).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
</script>

{#if known && place === 'more'}
  <!-- The quiet keys of an installed agent: Update, and its program where it is (a computer's own app). Round 18 (a
       tester's note): on a phone the row is in the agent's own card, so it says "Update"; its name is for a screen reader. -->
  {#if a.installed && !working}
    {#if touch}
      <button class="srow pkrow k afup" aria-label={WA.updateRow(a.name)} onclick={() => open('update')}><span class="sl">{WA.updateShort}</span><Icon name="chevron-right" size={16} /></button>
    {:else}
      <!-- Lane polish (Sam's item 13): "Update" as the phone says it; it sits beside the agent's name in its own row. -->
      <button class="lk k afmore" aria-label={WA.updateRow(a.name)} data-tip={WA.updateRow(a.name)} onclick={() => open('update')}>{WA.updateShort}</button>
    {/if}
  {/if}
{:else if known || (acp && place === 'body')}
  {#if a.signedOutAt && a.problem === 'not-signed-in'}
    <p class="afwarn" role="status"><Icon name="s9a-alert" size={14} /><span>{touch ? WA.stoppedPhone(when(a.signedOutAt)) : WA.stopped(a.name, when(a.signedOutAt))}</span></p>
  {/if}
  {#if working && job}
    <div class="afrun" aria-live="polite">
      <Icon name="loader-circle" size={14} />
      <b>{WA.rowWorking[job.kind]}</b>
      <span class="afln ell mono">{last}</span>
      <button class="btn out sm k" onclick={() => open(job.kind)}>{WA.showJob}</button>
    </div>
  {:else if acp}
    <!-- Its install, while it runs: above; an ACP agent updates and signs in its own way. -->
  {:else if a.problem === 'too-old'}
    <div class="afix">
      <span class="afq">{WA.tooOld}</span>
      <button class="btn out sm k" onclick={() => open('update')}><Icon name="s9a-up" size={14} />{WA.update}</button>
    </div>
  {:else if a.problem === 'not-signed-in' && signs}
    <div class="afix">
      <button class="btn pri sm k" onclick={() => open('signIn')}><Icon name="s9a-log-in" size={14} />{WA.signIn}</button>
      {#if a.signIn}
        <span class="afq">{WA.orRun} <code class="mono">{a.signIn}</code>{touch ? ` on ${computer}` : ` ${WA.inTerminal}`}</span>
        <button class="ib sm k" aria-label={W.copyCommand} data-tip={W.copyCommand} onclick={() => app.copy(a.signIn!)}><Icon name="copy" size={14} /></button>
      {/if}
    </div>
  {/if}
{/if}

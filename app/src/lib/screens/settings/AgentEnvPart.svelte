<script lang="ts">
  // r13-agents (Sam's item 16): an agent's own environment values under its row in Settings → Agents: their names (a
  // secret's marked, its value never shown), and Change, which opens them as a page of their own (EnvRows.svelte) with
  // Save. Read from the engine when the row first shows, and again after a save. Where the engine has none of this
  // (an engine before it) nothing shows.
  //
  // r16-devin (Sam: "i dont see the change environment value option in a lot of these", "it just disappeared after"):
  // every agent that isn't a bot has it, installed or not (Devin's WINDSURF_API_KEY can be set before it is installed);
  // a read under way keeps the last values it had; an answer older than the newest read is dropped; a read that fails
  // says so with Try again, and never hides the line. Before, any failed read set the values to nothing, which hid it,
  // and every list the engine sent read every row again, so an engine that answered late or not at all (her Health
  // page was blank too) took the lines away one by one.
  import HarnessProviders from './HarnessProviders.svelte';
  import { useApp } from '../../state/context';
  import type { Agent, AgentEnvValue } from '../../protocol/types';
  import { EngineError } from '../../protocol/types';
  import Icon from '../../ui/Icon.svelte';
  import SetPage from './SetPage.svelte';
  import EnvRows from './EnvRows.svelte';
  import { WAE } from './words-agent-env';
  import { W } from '../../words';
  import { problemOf, rowsOf, valuesOf, type EnvRow } from './agent-env';
  import './agent-env.css';
  import { WM } from './words-missing';
  import './agent-missing.css';
  import { useOn } from '../../agents-there/on';

  let { agent: a }: { agent: Agent } = $props();
  const app = useApp();
  const harness = $derived(a.id === 'harness');
  const there = useOn(app);
  const on = $derived(app.has('agent-env') && !a.bot && a.id !== 'fake');
  let values = $state<AgentEnvValue[] | null>(null);
  /** The last read's failure, while no read since has answered. */
  let failed = $state<string | null>(null);
  let reading = $state(false);
  // Each read's number: only the newest one's answer is taken.
  let asked = 0;
  let store = $state<'keystore' | 'file'>('keystore');
  let open = $state(false);
  let rows = $state<EnvRow[]>([]);
  let busy = $state(false);
  let tried = $state(false);
  let error = $state<string | null>(null);

  async function read() {
    const mine = ++asked;
    const id = a.id;
    reading = true;
    try {
      const r = await there.call('agent.env', { agentId: id });
      if (mine !== asked) return;
      values = r.values;
      store = r.store;
      failed = null;
    } catch (e) {
      if (mine !== asked) return;
      failed = e instanceof EngineError ? e.message : String(e);
    } finally {
      if (mine === asked) reading = false;
    }
  }
  // Read again whenever the engine sends the agent anew (its values may have been set elsewhere: Add an agent, a phone).
  $effect(() => {
    void a;
    if (on) void read();
  });
  function change() {
    rows = rowsOf(values ?? []).filter(row => !harness || row.key !== 'HARNESS_TURNS');
    tried = false;
    error = null;
    open = true;
  }
  function again() {
    void read();
  }
  async function save(e: SubmitEvent) {
    e.preventDefault();
    tried = true;
    error = problemOf(rows, WAE);
    if (error || busy) return;
    busy = true;
    try {
      const r = await there.call('agent.envSet', { agentId: a.id, values: valuesOf(rows) });
      // What it saved is newer than any read under way.
      asked++;
      reading = false;
      values = r.values;
      store = r.store;
      failed = null;
      app.say(harness ? "Prism settings saved." : WAE.saved(a.name));
      open = false;
    } catch (err) {
      error = err instanceof EngineError ? err.message : String(err);
    } finally {
      busy = false;
    }
  }
</script>

{#if on && (values || failed || reading)}
  <dl class="kv acpkv aekv" data-env={a.id}>
    <dt>{harness ? 'Providers' : WAE.short}</dt>
    <dd>
      {#if !values && failed}
        <span class="aefail" role="status"><Icon name="info" size={12} /><span>{WM.envFailed}{failed ? `: ${failed}` : ''}</span></span>
        <button class="lk k aeagain" onclick={again}>{WM.envTryAgain}</button>
      {:else if !values}
        <span class="dim">{WM.envReading}</span>
      {:else if harness}
        <span class="dim">{a.models.length ? a.models.length + ' models' : 'Connect a provider'}</span>
      {:else if values.length}
        <span class="aenames">{#each values as v (v.key)}<span class="aename mono" class:sec={v.secret} title={v.key}>{#if v.secret}<Icon name="lock" size={11} />{/if}<span class="ell">{v.key}</span></span>{/each}</span>
      {:else}<span class="dim">{WAE.none}</span>{/if}
      {#if values}<button class="lk k aechg" onclick={change} aria-label={harness ? "Configure Prism providers" : WAE.change + ": " + WAE.title(a.name)}>{harness ? "Configure" : WAE.change}</button>{/if}
      {#if values && failed}<span class="aefail" role="status" data-tip={failed}><Icon name="info" size={12} /><span>{WM.envFailed}</span></span><button class="lk k aeagain" onclick={again}>{WM.envTryAgain}</button>{/if}
    </dd>
  </dl>
{/if}
{#if open}
  <SetPage title={harness ? "Prism" : WAE.title(a.name)} lead={harness ? "Lumen’s built-in agent on this computer" : WAE.lead(a.name)} cls={harness ? "aepage prism-page" : "aepage"} scrollDialog={harness} onClose={() => (open = false)}>
    <form class="aabody aef" onsubmit={save}>
      {#if harness}<HarnessProviders bind:rows {store} />{:else}<EnvRows bind:rows agentId={a.id} {store} {tried} />{/if}
      {#if error}<p class="aehint bad" role="alert">{error}</p>{/if}
      <div class="row">
        <button type="button" class="btn quiet k" onclick={() => (open = false)}>{W.cancel}</button>
        <span class="sp"></span>
        <button class="btn pri k" type="submit" aria-disabled={busy}>{WAE.save}</button>
      </div>
    </form>
  </SetPage>
{/if}

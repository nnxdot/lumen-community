<script lang="ts">
  // At the end of a working reply (HELPERS.md): what the turn only waits on, with its own mark and how long it has
  // waited ("Waiting on 2 sub-agents", "Waiting on npm run dev", "Watching gh pr checks 12"; THREAD-19), or, when it
  // has said nothing for a long while with nothing waiting on the person, that it may be stuck, with Stop (AGENTS-31).
  // On a phone and the Fold this line also lists what the agent left running, since their message box floats over
  // the conversation; a computer shows those above its message box (LeftRunning). The time is the app's one clock.
  import { useApp } from '../../state/context';
  import { stepsCss, useStepsCss } from './css.svelte';
  import Icon from '../../ui/Icon.svelte';
  import { duration } from '../../time';
  import { WS } from '../../words-steps';
  import { leftRunning } from './subagents';
  import AgentWaitLine from './AgentWaitLine.svelte';
  import type { AgentEntry, WaitingOn } from '../../protocol/types';
  import { sidesOf } from '../side/side.svelte';
  import { activeHelpers, replyWait } from './helper-wait';

  let { e, threadId }: { e: AgentEntry; threadId?: string } = $props();
  const app = useApp();
  const sides = sidesOf(app);
  useStepsCss();
  const id = $derived(threadId ?? app.detail?.id);
  const s = $derived(threadId ? sides.shell(threadId) : id ? app.shells.get(id) : undefined);
  const known = $derived(id ? sides.byOwner.get(id) ?? [] : []);
  const active = $derived(activeHelpers(e.steps, threadId ? [] : app.detail?.entries ?? [], known));
  let previous: WaitingOn | undefined;
  const w = $derived((previous = replyWait(s, active, previous, { steps: e.steps, sides: known })));
  const quiet = $derived(s?.run === 'working' ? s.quietSince : undefined);
  const mark = $derived(!w ? 'clock' : w.agents ? 'git-fork' : w.commands ? 'terminal' : 'eye');
  const time = (ms: number) => duration(ms).replace(/\.\ds$/, 's');
  const left = $derived(app.layout !== 'computer' && e.state === 'working' ? leftRunning(e.steps) : []);
</script>

{#if !threadId && s?.run === 'working' && s.agentWait && id}
  <AgentWaitLine {id} />
{:else if quiet && stepsCss.ready}
  <div class="twl q" role="status">
    <Icon name="circle-alert" size={15} />
    <span class="wlw">{WS.quiet(Math.max(1, Math.round((app.now - quiet) / 60_000)))}</span>
    {#if id}<button class="lk red k" onclick={() => void app.stop(id)}>{WS.stop}</button>{/if}
  </div>
{:else if w && stepsCss.ready}
  <div class="twl" role="status">
    <Icon name={mark} size={15} />
    <span class="wlw ell">{WS.waiting(w)}</span>
    <span class="tm" aria-live="off">{time(app.now - w.since)}</span>
  </div>
{/if}
{#if left.length && stepsCss.ready}
  <ul class="twr" aria-label={WS.leftList}>
    {#each left as l (l.id)}
      <li>
        <Icon name={l.watch ? 'eye' : 'terminal'} size={14} />
        <span class="wlc ell">{l.watch ? (l.detail ?? l.command) : (l.command ?? l.detail)}</span>
        <span class="wls">{l.watch ? WS.leftWatching : WS.leftRunning}</span>
        <span class="tm">{time(app.now - l.startedAt)}</span>
      </li>
    {/each}
  </ul>
{/if}

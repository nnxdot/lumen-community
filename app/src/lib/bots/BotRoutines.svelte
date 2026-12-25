<script lang="ts">
  import { useApp } from '../state/context';
  import Pick from '../ui/Pick.svelte';
  import { bots } from './bots.svelte';
  import { newBot } from './open';
  import { scopeOf } from './overview';
  import BotSchedules from './channels/BotSchedules.svelte';
  import './channels/channels.css';
  const app = useApp();
  const b = bots(app);
  let id = $state('');
  const owner = $derived(b.find(id));
  let watch = $state(false);
  let event = $state('fails');
  let scenario = $state('match');
  const events = { fails: 'Failure', needs: 'Question or permission request', finishes: 'Finished or ready for review' };
  const result = $derived.by(() => {
    if (!owner) return '';
    const w = owner.watch;
    if (b.paused || !owner.on) return 'No notification while paused or off.';
    if (w.scope === 'none' || (w.scope === 'projects' && !w.projectIds?.length) || (w.scope === 'threads' && !w.threadIds?.length)) return 'No threads in scope.';
    if (scenario === 'outside' && w.scope !== 'all') return 'Outside this watch’s scope.';
    if (!w[event as keyof typeof events]) return 'Observed quietly. This alert is off.';
    if (scenario === 'repeat' && event !== 'finishes') return 'A repeat within 30 minutes shares a Today card for the same bot, thread and event.';
    return 'Eligible to notify. The first matching bot reports it. No agent run is needed.';
  });
</script>

<div class="bo-title">
  <h2>Routines</h2>
  {#if owner}<button class="lk k" onclick={() => id = ''}>Close</button>
  {:else if b.list.length}<button class="btn pri k" onclick={() => { id = b.list[0].id; watch = !app.has('bot-schedules'); }}>New routine</button>
  {:else}<button class="btn pri k" onclick={() => newBot(app)}>New bot</button>{/if}
</div>
{#if owner}
  <div class="bo-panel">
    <Pick label="Bot" pick="routine-owner" options={b.list.map(x => ({value:x.id,label:x.name}))} value={id} onpick={v => id = v}/>
    <div class="bo-actions">
      {#if app.has('bot-schedules')}<button class="btn out k" aria-pressed={!watch} onclick={() => watch = false}>Schedule or webhook</button>{/if}
      <button class="btn out k" aria-pressed={watch} onclick={() => watch = true}>Thread watch</button>
    </div>
    {#if watch}
      <p>Current watch · {scopeOf(owner)}. Watches notify you without running an agent.</p>
      <button class="btn out k" onclick={() => { b.focus = 'watch'; b.open(id,'settings'); }}>Configure watch</button>
      <h3>Test the current watch</h3>
      <Pick label="Event" pick="watch-event" value={event} options={Object.entries(events).map(([value,label]) => ({value,label}))} onpick={v => event = v}/>
      <Pick label="Scenario" pick="watch-scenario" value={scenario} options={[{ value:'match', label:'Matching thread' },{ value:'outside', label:'Outside the selection' },{ value:'repeat', label:'Repeat alert' }]} onpick={v => scenario = v}/>
      <p role="status">{result}</p>
    {:else}
      {#key id}<BotSchedules bot={owner} expanded/>{/key}
    {/if}
  </div>
{/if}

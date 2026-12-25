<script lang="ts">
  // Item 99 (her pick B in r27-notes/19-limit.html): the reply ended on the agent's usage limit. Round 28 (item 100,
  // her pick B in r28-notes/20-end-strips.html): it is the first row of the one card at the thread's end
  // (endcard/EndCard.svelte), the same parts as every row: an amber hourglass, "<Agent>'s limit" and when it is back
  // ("back in 2 h 14 m", counted down by the app's one clock from the reply's `resetsAt`), one key and the end slot.
  // Item 118: under the title, the agent's own words on its limit as it sent them (its links pressable), wrapping
  // neatly; "back later" only where it said nothing and no reset time is known. The red failure block is not drawn for
  // it (AgentMsg). The row's one key is Move to, and its menu holds the rest:
  // - Go on when it's back: the short "Go on" put in the thread's queue for `resetsAt` (Send Later), so the thread goes
  //   on by itself with the same agent. Then the key reads "Goes on at 6:30 PM", and the end slot's x takes it back out
  //   (as does the menu's first item).
  // - the other agents that can run this thread, each with what it has left (the foot's figure), the one with the most
  //   left first. Picking one switches the thread's agent (as the picker does: the switch line shows) and sends the same
  //   "Go on".
  // Once the reset has passed: "<Agent> is back" and the key is Go on (R). The row goes (floats off) once the thread is
  // no longer held on the limit.
  import { DropdownMenu } from 'bits-ui';
  import type { AgentEntry } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import AgentIcon from '../../ui/AgentIcon.svelte';
  import Icon from '../../ui/Icon.svelte';
  import Kbd from '../../ui/Kbd.svelte';
  import Menu from '../../ui/Menu.svelte';
  import { meterTone } from '../../words';
  import { WLIM } from '../../computer/words-r27-computer';
  import { goOn, goOnQueued, isBack, limitOf, movesFor } from './limit';
  import { float, join, leaving } from '../endcard/motion';
  import { quotaWords } from '../endcard/quota';
  import QuotaText from '../endcard/QuotaText.svelte';
  import './limit.css';

  let { id }: { id: string } = $props();
  const app = useApp();
  const held = $derived(limitOf(app, id));
  // The reply as it was last held, so the row's words stay while it floats away.
  let kept: AgentEntry | undefined = $state();
  $effect.pre(() => {
    if (held) kept = held;
  });
  const e = $derived((held ?? kept) as AgentEntry);
  const name = $derived(app.agentName(e?.agentId));
  const said = $derived(quotaWords(e));
  const v = $derived(app.detail?.id === id ? app.detail : null);
  const queued = $derived(v && e ? goOnQueued(v.queue, e) : undefined);
  const back = $derived(!!e && isBack(e, app.now));
  const left = $derived(e?.resetsAt !== undefined ? e.resetsAt - app.now : undefined);
  const moves = $derived(movesFor(app, id));
  let busy = $state(false);

  /** A time as the line says it: "6:30 PM" today or tomorrow, with the day when it is further away. */
  function clockOf(t: number): string {
    const far = t - Date.now() > 20 * 3600_000;
    return new Date(t).toLocaleString([], far ? { weekday: 'short', hour: 'numeric', minute: '2-digit' } : { hour: 'numeric', minute: '2-digit' });
  }

  // The app's clock ticks by itself only while an agent works; while this line counts down it is moved on at each
  // minute (and at the reset itself), so the words and the keys change when they should.
  $effect(() => {
    const at = held?.resetsAt;
    if (at === undefined || back) return;
    const until = at - Date.now();
    const next = Math.max(250, Math.min(until + 50, 60_000 - (Date.now() % 60_000) + 50));
    const t = setTimeout(() => app.tickClock(), next);
    void app.now;
    return () => clearTimeout(t);
  });

  async function later() {
    if (!e || e.resetsAt === undefined || busy) return;
    busy = true;
    try {
      await app.engine.call('thread.send', { id, text: WLIM.goOnText, at: e.resetsAt });
      app.say(WLIM.willGoOn(name, clockOf(e.resetsAt)));
    } catch (err) {
      app.fail(err);
    } finally {
      busy = false;
    }
  }
  async function cancel() {
    if (!queued || busy) return;
    busy = true;
    try {
      await app.engine.call('thread.unqueue', { id, queuedId: queued.id });
      app.say(WLIM.wontGoOn);
    } catch (err) {
      app.fail(err);
    } finally {
      busy = false;
    }
  }
  async function move(agentId: string) {
    if (busy) return;
    busy = true;
    try {
      // The "Go on" waiting for the reset would go to the new agent too: it is taken out first.
      if (queued) await app.engine.call('thread.unqueue', { id, queuedId: queued.id });
      await app.setAgent(id, agentId);
      if (await goOn(app, id)) app.say(WLIM.movedTo(app.agentName(agentId)));
    } catch (err) {
      app.fail(err);
    } finally {
      busy = false;
    }
  }
</script>

{#if held}
  <div class="endr limline" class:back role="status" in:join out:float onoutrostart={leaving}>
    <div class="eri" class:etwo={!!said && !back}>
      <span class="emk {back ? 'grn' : 'amb'}" aria-hidden="true"><Icon name={back ? 'circle-check' : 'hourglass'} size={16} /></span>
      <span class="etx">
        <span class="etl bidi">
          {#if back}<b>{WLIM.isBack(name)}</b>{:else}<b>{WLIM.limit(name)}</b>{#if left !== undefined}<span class="ew">{WLIM.backIn(left)}</span>{:else if !said}<span class="ew">{WLIM.backLater}</span>{/if}{/if}
        </span>
        {#if said && !back}<QuotaText text={said} cls="emsg" />{/if}
      </span>
      <span class="ekey">
        {#if back}
          <button class="ekb go k limb limgo" disabled={busy} onclick={() => goOn(app, id)}>{WLIM.goOn} {#if app.layout === 'computer'}<Kbd k="Ctrl+Shift+Y" />{/if}</button>
        {:else}
          <Menu label={WLIM.moveTo} cls="ekb chev k limb limmv{queued ? ' on limq' : ''}" disabled={busy} popCls="limpop" align="end">
            {#snippet button()}{#if queued}<Icon name="clock" size={14} /><span class="ell">{WLIM.goesOnAt(clockOf(queued.sendAt ?? e.resetsAt ?? 0))}</span>{:else}{WLIM.moveTo}{/if}<Icon name="chevron-down" size={13} />{/snippet}
            {#if queued}
              <DropdownMenu.Item class="pi limlater" onSelect={cancel}><Icon name="x" size={15} /><span class="ell">{WLIM.cancel}</span></DropdownMenu.Item>
              <DropdownMenu.Separator class="sepr" />
            {:else if e.resetsAt !== undefined}
              <DropdownMenu.Item class="pi limlater" onSelect={later}><Icon name="clock" size={15} /><span class="ell">{WLIM.goOnLater}</span><span class="sp"></span><span class="limleft">{clockOf(e.resetsAt)}</span></DropdownMenu.Item>
              <DropdownMenu.Separator class="sepr" />
            {/if}
            <div class="limhd" role="presentation">{WLIM.moveHead}</div>
            {#each moves as m (m.a.id)}
              <DropdownMenu.Item class="pi" onSelect={() => move(m.a.id)}>
                <AgentIcon agentId={m.a.id} size={15} /><span class="ell">{m.a.name}</span><span class="sp"></span>
                {#if m.left !== null}<span class="limleft mtx-{meterTone(m.left)}">{WLIM.left(m.left)}</span>{:else}<span class="limleft">{WLIM.unknownLeft}</span>{/if}
              </DropdownMenu.Item>
            {:else}
              <div class="limnone">{WLIM.none}</div>
            {/each}
          </Menu>
        {/if}
      </span>
      <span class="eend">{#if queued && !back}<button class="ib k limx" aria-label={WLIM.cancel} data-tip={WLIM.cancel} disabled={busy} onclick={cancel}><Icon name="x" size={13} /></button>{/if}</span>
    </div>
  </div>
{/if}

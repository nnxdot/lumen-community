<script lang="ts">
  // Round 27 (lane updates, Sam's 59; drawing r27-notes/3-foot-updates): Not now at the foot of the updates pop-up
  // and sheet. Every update listed is put off on this device for an hour, until tomorrow at 9:00, for a week, or this
  // build is skipped (snooze.ts); the key leaves the foot and comes back when the time is up or something newer is out.
  // What was chosen is said once; Settings, About says it while they wait, with Resume.
  import { DropdownMenu } from 'bits-ui';
  import Menu from '../ui/Menu.svelte';
  import Icon from '../ui/Icon.svelte';
  import { useApp } from '../state/context';
  import { putOff } from './snooze.svelte';
  import { untilOf, type SnoozeFor } from './snooze';
  import { WR27U } from '../words-r27-updates';

  let { build, onDone }: { build?: number; onDone: () => void } = $props();
  const app = useApp();
  const ICON: Record<SnoozeFor, string> = { hour: 'clock', tomorrow: 'moon', week: 'calendar-clock', skip: 'ban' };
  const TIMED: SnoozeFor[] = ['hour', 'tomorrow', 'week'];
  const morning = $derived(untilOf('tomorrow', app.minute)!);
  function pick(f: SnoozeFor) {
    const now = Date.now();
    putOff(app, f);
    const until = untilOf(f, now);
    app.say(until === undefined ? WR27U.skipped(build) : WR27U.waitUntil(until, now));
    onDone();
  }
</script>

<Menu label={WR27U.notNow} tip={WR27U.notNowTip} cls="btn out sm k upd-nn" align="end" popCls="upd-nnm">
  {#snippet button()}<span>{WR27U.notNow}</span><Icon name="chevron-down" size={14} />{/snippet}
  {#each TIMED as f (f)}
    <DropdownMenu.Item class="pi" onSelect={() => pick(f)} data-not-now={f}><Icon name={ICON[f]} />{WR27U.choice[f]}{#if f === 'tomorrow'}<span class="sp"></span><span class="mq num">{WR27U.ends(morning)}</span>{/if}</DropdownMenu.Item>
  {/each}
  <DropdownMenu.Separator class="sepr" />
  <DropdownMenu.Item class="pi" onSelect={() => pick('skip')} data-not-now="skip"><Icon name={ICON.skip} />{build ? WR27U.skipBuild(build) : WR27U.skipThese}</DropdownMenu.Item>
</Menu>

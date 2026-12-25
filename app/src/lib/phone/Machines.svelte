<script lang="ts">
  // Preserve the machines route so existing deep links and back navigation still work.
  import BoatPhoneRow from '../boat/BoatPhoneRow.svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { WP } from '../words-phone';
  import { WR } from '../words-reach';
  import UsageCard from '../screens/UsageCard.svelte';
  import { SCHEDULES } from '../schedules/store.svelte';
  import { SPENDING } from '../screens/spend/store.svelte';
  import { W } from '../words';
  const app = useApp();
  const failed = $derived((app.schedules.list ?? []).filter((s) => s.look === 'failed').length);
</script>

<div class="mcards m14">
  <div class="active-computer ell">{app.guest ? 'Guest on' : app.status === 'open' ? 'Connected to' : 'Connecting to'} {app.machineName || app.machines.find(m => m.self)?.name || 'this computer'}</div>
  {#if !app.guest}
    <UsageCard />
    {#if app.has('schedules') || app.has('spend')}
      <div class="mblock">
    {#if app.has('schedules')}
      <button class="mrow k" onclick={() => app.setNav('schedules')}><Icon name="calendar-clock" size={16} /><span class="ell">{SCHEDULES}</span><span class="sp"></span>{#if failed}<i class="mfail">{WR.failedSchedules(failed)}</i>{:else if app.schedules.looks}<i class="mlook">{app.schedules.looks}</i>{/if}<Icon name="chevron-right" size={16} class="chev" /></button>
    {/if}
    {#if app.has('spend')}
      <button class="mrow k" onclick={() => app.setNav('spend')}><Icon name="chart-no-axes-column" size={16} /><span class="ell">{SPENDING}</span><span class="sp"></span><Icon name="chevron-right" size={16} class="chev" /></button>
    {/if}
      </div>
    {/if}
    <BoatPhoneRow />
  {/if}
  <div class="mblock">
    {#if !app.guest && app.has('account') && app.has('profiles')}
      <button class="mrow k" onclick={() => app.openSettings('profile')}><Icon name="user" size={16} /><span class="ell">Profile</span><span class="sp"></span><Icon name="chevron-right" size={16} class="chev" /></button>
    {/if}
    <button class="mrow k" onclick={() => app.openSettings()}><Icon name="settings" size={16} /><span class="ell">{W.settings}</span><span class="sp"></span><Icon name="chevron-right" size={16} class="chev" /></button>
  </div>
  {#if app.client && app.demo}
    <div class="mblock">
      <button class="mrow red k" onclick={() => app.openSheet('forget')}><Icon name="x" size={16} /><span class="ell">{WP.leaveDemo}</span></button>
    </div>
  {/if}
</div>

<style>
  .active-computer { color:var(--color-m1); font-size:13px; padding:6px; }
  .mcards .mrow { min-height:50px; }
</style>

<script lang="ts">
  import { inboxScopes } from '../inbox/scopes';
  // Round 10 (lane r10-list; locked-2026-11-26/locked-dark.png): the row under the title row, 32 px: the place's
  // filters as small chips (the chosen one a soft fill of the text colour, each count in its state's colour, no
  // outline, no underline, no rule under the row), then the project picker and the filter key at its right. Threads:
  // All, Working, Waiting and More (ThreadChips). Review: Ready. A machine or a tag chosen from the filter key or a
  // menu shows as one more chip that clears it.
  // Round 26 (lane inbox, Sam's 31; drawing r26-notes/2-inbox.html, B): the Inbox has no tabs. Its row is the project
  // picker as a named chip at the left, then the filter key, which shows a dot while any filter is set; a computer or
  // a tag chosen shows as a chip under the row, only while it is set. (Search stays where it is on every place, at
  // the right of the title row just above.) Sam's 8: the filter key's choices have the computers, "All computers"
  // first, each with its online dot.
  import { DropdownMenu } from 'bits-ui';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import Menu from '../ui/Menu.svelte';
  import Count from '../ui/Count.svelte';
  import { W, n0 } from '../words';
  import ProjectPicker from './ProjectPicker.svelte';
  import { ThreadChips, openPop } from './lazy.svelte';
  import { WPL } from './words-places';
  import { WI } from '../words-inbox';
  import { WR26 } from '../words-r26-inbox';
  import { machineIcon } from '../inbox/computers';
  import { listDensity, setDensity, type Density } from '../inbox/density.svelte';
  import '../inbox/groups.css';
  import GroupKey from '../inbox/GroupKey.svelte';

  let { review }: { review: number } = $props();
  const app = useApp();
  $effect(() => {
    if (app.nav === 'inbox' && app.inboxScope === 'All') void ThreadChips.get();
  });
  const filtered = $derived(!!app.filter || (app.nav === 'inbox' && app.inboxScope !== 'Inbox'));
  const fm = $derived(app.filter && 'machineId' in app.filter ? app.machine(app.filter.machineId) : undefined);
  const ft = $derived(app.filter && 'tag' in app.filter ? '#' + app.filter.tag : undefined);
  const other = $derived(fm?.name ?? ft);
  // A choice from the filter key keeps the place it was made in (the Machines place shows the Inbox).
  const here = $derived(app.nav === 'machines' ? 'inbox' : app.nav);
  const machines = () => {
    const k = document.querySelector<HTMLElement>('.pl-foot .pl-mach');
    if (k) setTimeout(() => openPop('machines', k));
  };
</script>

<div class="pl-filt" class:r26f={app.nav === 'inbox'}>
  {#if app.nav === 'inbox' && app.inboxScope !== 'All'}
    {#if app.projects.length || !app.client}<ProjectPicker named />{/if}
    <GroupKey place="inbox" />
  {:else if app.nav === 'inbox' && app.inboxScope === 'All'}
    <div class="pl-chips" role="group" aria-label={WPL.filters}>
      {#if other}<button class="pl-chip k on pl-clear" onclick={() => app.setFilter(null)} aria-label="{W.everything}: {other}"><span class="ell bidi">{other}</span><Icon name="x" size={12} /></button>{/if}
      {#if ThreadChips.c}<ThreadChips.c />{/if}
    </div>
  {:else}
    <div class="pl-chips" role="group" aria-label={WPL.filters}>
      <span class="pl-chip on">{W.ready}{#if review}<span class="pl-cn ct-chg"><Count text={n0(review)} /></span>{/if}</span>
    </div>
  {/if}
  <span class="pl-sp"></span>
  {#if app.nav === 'inbox' && app.inboxScope === 'All'}<GroupKey place="threads" short />{/if}
  {#if app.nav !== 'inbox' && (app.projects.length || !app.client)}<ProjectPicker />{/if}
  <Menu label={filtered ? WR26.filterOn : W.filter} tip={W.filter} cls="ib k pl-fkey{filtered ? ' r26on' : ''}">
    {#snippet button()}<Icon name="list-filter" size={16} />{/snippet}
    {#if app.nav === 'inbox'}
      <DropdownMenu.Group>
        <DropdownMenu.GroupHeading class="pgh">Conversations</DropdownMenu.GroupHeading>
        {#each inboxScopes as scope}
          <DropdownMenu.Item class="pi" data-inbox-scope={scope} onSelect={() => app.setInboxScope(scope)}>
            <span class="ell">{scope}</span><span class="sp"></span>
            {#if app.inboxScope === scope}<Icon name="check" size={15} class="tick" />{/if}
          </DropdownMenu.Item>
        {/each}
      </DropdownMenu.Group>
      <DropdownMenu.Separator class="sepr" />
    {/if}
    {#if app.has('tags')}{#await import('../screens/FilterTags.svelte') then M}<M.default />{/await}{/if}
    {#if app.machines.length > 1}
      <DropdownMenu.Group>
        <DropdownMenu.GroupHeading class="pgh">{WR26.computer}</DropdownMenu.GroupHeading>
        <DropdownMenu.Item class="pi" onSelect={() => fm && app.setFilter(null, here)}><Icon name="monitor" /><span class="ell">{WR26.allComputers}</span><span class="sp"></span>{#if !fm}<Icon name="check" size={15} class="tick" />{/if}</DropdownMenu.Item>
        {#if app.machines.length > 8}
          <!-- Twenty machines are no menu's rows: the machines list, with its find field, has them all. -->
          <DropdownMenu.Item class="pi" onSelect={machines}><Icon name="monitor" /><span class="ell">{WPL.machines}…</span></DropdownMenu.Item>
        {:else}
          {#each app.machines as m (m.id)}
            <DropdownMenu.Item class="pi" onSelect={() => app.setFilter({ machineId: m.id }, here)}><Icon name={machineIcon(m)} /><span class="ell bidi">{m.name}</span><i class="r26dot" class:on={m.online} role="img" aria-label={m.online ? WR26.online : WR26.offline}></i><span class="sp"></span>{#if fm?.id === m.id}<Icon name="check" size={15} class="tick" />{/if}</DropdownMenu.Item>
          {/each}
        {/if}
      </DropdownMenu.Group>
    {:else if app.machines.length}
      <DropdownMenu.Group>
        <DropdownMenu.GroupHeading class="pgh">{W.on}</DropdownMenu.GroupHeading>
        {#each app.machines as m (m.id)}
          <DropdownMenu.Item class="pi" onSelect={() => app.setFilter({ machineId: m.id }, here)}><Icon name={machineIcon(m)} /><span class="ell bidi">{m.name}</span></DropdownMenu.Item>
        {/each}
      </DropdownMenu.Group>
    {/if}
    {#if app.filter}
      <DropdownMenu.Separator class="sepr" />
      <DropdownMenu.Item class="pi" onSelect={() => app.setNav(app.nav === 'machines' ? 'inbox' : app.nav)}><Icon name="x" />{W.everything}</DropdownMenu.Item>
    {/if}
    <!-- Round 23 (Sam's 9): the list's density on this device. -->
    {#if app.machines.length || app.filter || app.has('tags')}<DropdownMenu.Separator class="sepr" />{/if}
    <DropdownMenu.Group>
      <DropdownMenu.GroupHeading class="pgh">{WI.density}</DropdownMenu.GroupHeading>
      <DropdownMenu.RadioGroup value={listDensity.v} onValueChange={(v) => setDensity(v as Density)} aria-label={WI.density}>
        {#each [['comfortable', WI.comfortable], ['compact', WI.compact]] as [v, l] (v)}
          <DropdownMenu.RadioItem class="pi" value={v} data-density={v} closeOnSelect>
            {#snippet children({ checked })}<span class="ell">{l}</span><span class="sp"></span>{#if checked}<Icon name="check" size={15} class="tick" />{/if}{/snippet}
          </DropdownMenu.RadioItem>
        {/each}
      </DropdownMenu.RadioGroup>
    </DropdownMenu.Group>
  </Menu>
</div>
{#if (other && app.inboxScope !== 'All') || (app.nav === 'inbox' && app.inboxScope !== 'Inbox')}
  <div class="r26chips" role="group" aria-label={WPL.filters}>
    {#if app.nav === 'inbox' && app.inboxScope !== 'Inbox'}
      <button class="r26chip k" onclick={() => app.setInboxScope('Inbox')} aria-label={WR26.clearFilter(app.inboxScope)}>{app.inboxScope}<Icon name="x" size={12} /></button>
    {/if}
    {#if other && app.inboxScope !== 'All'}
    <button class="r26chip k" onclick={() => app.setFilter(null, here)} aria-label={WR26.clearFilter(other)}>{#if fm}<Icon name={machineIcon(fm)} size={13} />{/if}<span class="ell bidi">{other}</span><Icon name="x" size={12} /></button>
    {/if}
    {#if app.nav === 'inbox' && app.inboxScope !== 'Inbox' && app.filter}
      <button class="lk k reset-inbox" onclick={() => app.setNav('inbox')}>Clear all</button>
    {/if}
  </div>
{/if}

<style>
  .reset-inbox { flex:none; padding:4px 8px; font-size:13px; margin-inline-start:auto; }
</style>

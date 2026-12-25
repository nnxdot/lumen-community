<script lang="ts">
  // Round 15 (lane desk, item 5): the projects in a phone's and the Fold's filter sheet (phone/Sheets.svelte), as in
  // the computer's project picker. A tap on a name shows just that project and closes the sheet, as before; the check
  // box at the row's end adds the project to what the list shows or takes it out, and the sheet stays. "Everything"
  // (below the machines, in the sheet) clears the set.
  // Round 26 (lane inbox): a choice keeps the place it was made in (the Inbox has the project filter too, Sam's 31),
  // and with more than one computer the projects sit under each computer's name and its dot (Sam's 8).
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import ProjectIcon from '../ui/ProjectIcon.svelte';
  import { chosenProjects, toggled } from '../state/projects-filter';
  import { WPK } from './words-pick';
  import { WR26 } from '../words-r26-inbox';
  import { byComputer, machineIcon } from '../inbox/computers';
  import CloudMark from '../cloud/CloudMark.svelte';
  import { keep, providerOf } from '../cloud/cloud.svelte';
  import type { Project } from '../protocol/types';
  import '../inbox/groups.css';

  let { after }: { after: (fn: () => unknown) => void } = $props();
  const app = useApp();
  // r27 (lane settings, Sam's 62): a cloud computer heads its group with its provider's mark.
  $effect(() => keep(app));
  const set = $derived(chosenProjects(app.filter));
  const here = $derived(app.nav === 'machines' ? 'inbox' : app.nav);
  const groups = $derived(app.machines.length > 1 ? byComputer(app.projects, app.machines, app.peekShells(() => [...app.shells.values()])) : null);
</script>

{#if groups}
  {#each groups as g (g.machine?.id ?? '')}
    <div class="r26grp" role="group" aria-label={g.machine ? WR26.computerGroup(g.machine.name, g.machine.online) : undefined}>
      {#if g.machine}<div class="sgh r26mh" aria-hidden="true">{#if providerOf(g.machine.id)}<CloudMark provider={providerOf(g.machine.id)!} size={22} radius="var(--radius-6)" />{:else}<Icon name={machineIcon(g.machine)} size={14} />{/if}<span class="ell bidi">{g.machine.name}</span><i class="r26dot" class:on={g.machine.online}></i></div>{/if}
      {#each g.projects as p (p.id)}{@render prow(p)}{/each}
    </div>
  {/each}
{:else}
  {#each app.projects as p (p.id)}{@render prow(p)}{/each}
{/if}

{#snippet prow(p: Project)}
  {@const on = set.includes(p.id)}
  <div class="sprw">
    <button class="mrow k" class:on onclick={() => after(() => app.setFilter({ projectId: p.id }, here))}><ProjectIcon project={p} size={18} /><span class="ell bidi">{p.name}</span></button>
    <button class="sptick k" class:on role="checkbox" aria-checked={on} aria-label={WPK.tick(p.name)} onclick={() => app.setFilter(toggled(app.filter, p.id), here)}><i class="pl-box">{#if on}<Icon name="check" size={14} />{/if}</i></button>
  </div>
{/snippet}

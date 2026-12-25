<script lang="ts">
  // Round 10 (lane r10-list): the project picker in the filter row, an outlined 26 px key with a small arrow. With a
  // project chosen it shows that project's mark and name. It opens the projects' menu (ProjectsMenu, loaded when first
  // opened). Round 15 (lane desk, item 5): with several chosen it says how many.
  // Round 26 (lane inbox, Sam's 31; drawing r26-notes/2-inbox.html, B): the three overlapping marks and "+10" are gone;
  // they said nothing about what is shown. `named` (the Inbox, at the left of its row): the chip says it in words, "All
  // projects" with its arrow. Elsewhere, at the row's right beside the place's own chips, with every project shown it
  // is the folder and the arrow.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import ProjectIcon from '../ui/ProjectIcon.svelte';
  import { ProjectsMenu, openPop, pops, closePop } from './lazy.svelte';
  import { WPL } from './words-places';
  import { WPK } from './words-pick';
  import { chosenProjects } from '../state/projects-filter';

  let { named = false }: { named?: boolean } = $props();
  const app = useApp();
  const set = $derived(chosenProjects(app.filter).map((id) => app.project(id)).filter((p) => p !== undefined));
  const chosen = $derived(set.length === 1 ? set[0] : undefined);
  const several = $derived(set.length > 1);
  let key: HTMLButtonElement | undefined = $state();
  const label = $derived(chosen ? WPL.showingProject(chosen.name) : several ? WPK.showing(set.map((p) => p.name)) : WPL.allProjects);
</script>

<button
  class="pl-pick k"
  class:one={!!chosen}
  class:many={several}
  class:named
  class:on={pops.open === 'projects'}
  bind:this={key}
  aria-label="{WPL.projectsKey}: {label}"
  data-tip={pops.open === 'projects' || named ? undefined : label}
  aria-haspopup="dialog"
  aria-expanded={pops.open === 'projects'}
  onclick={() => key && openPop('projects', key)}
>
  {#if chosen}
    <ProjectIcon project={chosen} size={18} /><span class="pl-pn ell bidi">{chosen.name}</span>
  {:else if several}
    <span class="pl-pn ell">{WPK.several(set.length)}</span>
  {:else if named}
    <span class="pl-pn ell">{WPL.allProjects}</span>
  {:else}
    <Icon name="folder" size={15} />
  {/if}
  <Icon name="chevron-down" size={13} />
</button>
{#if pops.open === 'projects' && ProjectsMenu.c && pops.from}<ProjectsMenu.c anchor={pops.from} onClose={closePop} />{/if}

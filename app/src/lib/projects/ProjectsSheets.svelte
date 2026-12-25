<script lang="ts">
  // PROJECTS.md: whichever of a project's sheets is open (projects/open.svelte.ts), in every layout.
  // R9Sheet's own look, as Settings' sheets have it.
  import '../screens/settings/r9.css';
  import { pj } from './open.svelte';
  import NewProject from './NewProject.svelte';
  import ScriptsSheet from './ScriptsSheet.svelte';
  import AllowedSheet from './AllowedSheet.svelte';
  import RunSheet from './RunSheet.svelte';
  import MakeProject from './MakeProject.svelte';
  import MoveSheet from './MoveSheet.svelte';

  const close = () => (pj.open = null);
</script>

{#if pj.open?.kind === 'new'}
  {#key pj.open}<NewProject machineId={pj.open.machineId} forNew={pj.open.forNew} onClose={close} />{/key}
{:else if pj.open?.kind === 'scripts'}
  {#key pj.open}<ScriptsSheet id={pj.open.id} onClose={close} />{/key}
{:else if pj.open?.kind === 'allowed'}
  {#key pj.open}<AllowedSheet id={pj.open.id} onClose={close} />{/key}
{:else if pj.open?.kind === 'run'}
  {#key pj.open}<RunSheet threadId={pj.open.threadId} onClose={close} />{/key}
{:else if pj.open?.kind === 'fromThread'}
  {#key pj.open}<MakeProject threadId={pj.open.threadId} onClose={close} />{/key}
{:else if pj.open?.kind === 'move'}
  {#key pj.open}<MoveSheet id={pj.open.id} onClose={close} />{/key}
{/if}

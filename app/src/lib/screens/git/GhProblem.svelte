<script lang="ts">
  // A GitHub list that could not be read: gh not on the computer, signed out (with GitHub's sign-in right here), a
  // remote that is not on GitHub (to the project's settings), or what gh said.
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { repoOf, type GhProblem } from './repo.svelte';
  import { WG } from './words-git';
  import SignInCard from './SignInCard.svelte';

  let { p, where, touch = false }: { p: GhProblem; where: string; touch?: boolean } = $props();
  const app = useApp();
  const r = repoOf(app);
</script>

<div class="gprob">
  {#if p.k === 'signed-out'}
    <SignInCard machineId={r.project?.machineId} {where} {touch} out />
  {:else}
    <Icon name={p.k === 'not-github' ? 'globe' : 'circle-alert'} size={18} />
    <p>{r.ghWords(p, where)}</p>
    {#if p.k === 'not-github'}<button class="btn out k" onclick={() => app.openSettings('projects')}><Icon name="settings" size={15} />{WG.projectSettings}</button>{/if}
    {#if p.k === 'missing' || p.k === 'other'}<button class="btn out k" onclick={() => r.load(r.tab, true)}><Icon name="refresh-cw" size={15} />{WG.refresh}</button>{/if}
  {/if}
</div>

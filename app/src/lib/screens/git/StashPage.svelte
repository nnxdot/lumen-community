<script lang="ts">
  import GitSkeleton from "./GitSkeleton.svelte";
  // A stash's page (PANELS-14): what it holds and where it was made, and Apply, Apply and remove, Drop (asked first).
  // It is named to the engine by its commit, so a list renumbered since never reaches another one.
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import Path from '../../ui/Path.svelte';
  import Ask from '../Ask.svelte';
  import { age } from '../../time';
  import { dot } from '../../words';
  import { repoOf } from './repo.svelte';
  import { WG } from './words-git';

  let { id, phone = false }: { id: string; phone?: boolean } = $props();
  const app = useApp();
  const r = repoOf(app);
  const s = $derived(r.stashes?.find((x) => x.id === id));
  let dropping = $state(false);
  async function act(action: 'apply' | 'pop' | 'drop') {
    const x = await r.act(action, () => app.engine.call('git.stash', { ...r.place, action, id }), ['branches'], action === 'drop' ? WG.dropped : WG.applied);
    if (x) {
      r.stashes = x.stashes;
      if (action !== 'apply') r.item = null;
    }
  }
</script>

{#if s}
  <div class="gpage">
    <h2 class="gtitle bidi">{s.message}</h2>
    <p class="gmeta"><span class="ell">{dot(s.branch ? WG.onBranch(s.branch) : undefined, age(s.at, app.minute), WG.files(s.files.length))}</span></p>
    <div class="glist">
      {#each s.files as f (f)}<div class="glr"><Icon name="file" size={15} /><Path path={f} /></div>{/each}
    </div>
    <div class="gkeys">
      <button class="btn pri k" aria-busy={r.doing === 'pop'} onclick={() => act('pop')}><Icon name="arrow-down" size={15} />{WG.pop}</button>
      <button class="btn out k" aria-busy={r.doing === 'apply'} onclick={() => act('apply')}>{WG.applyKeep}</button>
      <button class="btn danger k" onclick={() => (dropping = true)}>{WG.drop}…</button>
    </div>
  </div>
  {#if dropping}<Ask title={WG.dropAsk} text={WG.dropText} yes={WG.drop} danger onYes={() => ((dropping = false), act('drop'))} onDone={() => (dropping = false)} />{/if}
{:else}
  <GitSkeleton label={WG.loading} detail />
{/if}

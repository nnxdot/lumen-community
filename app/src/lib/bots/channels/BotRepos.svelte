<script lang="ts">
  // The repositories a bot works on (BOTS-03, docs/CHANNELS.md): her git projects, each a switch. It works in a copy of
  // its own on its own branches and gives work back only through Lumen, never to main.
  import type { Bot } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import ProjectIcon from '../../ui/ProjectIcon.svelte';
  import { chans } from './channels.svelte';
  import { WCH } from './words-channels';
  import { WB24 } from '../words-r24-botset';

  let { bot }: { bot: Bot } = $props();
  const app = useApp();
  const git = $derived(app.projects.filter((p) => p.isGit));
  const r = $derived(chans.repos[bot.id]);
  const on = (id: string) => !!r?.repos.includes(id);
  async function toggle(id: string) {
    const now = r?.repos ?? [];
    const next = now.includes(id) ? now.filter((x) => x !== id) : [...now, id];
    try {
      chans.repos[bot.id] = await app.engine.call('bot.repos', { id: bot.id, repos: next });
    } catch (e) {
      app.warn(e instanceof Error ? e.message : String(e));
    }
  }
</script>

<!-- Round 24 (lane botset): a group of its own, the projects as chips she ticks. -->
<section class="bsg" id="bsec-repos">
  <h3 class="b24gh">{WB24.repos}<small>{WB24.reposNote(r?.prefix ?? 'lumi/')}</small></h3>
  <div class="card bbox">
    <div class="b24row b24chips chn-repos" role="group" aria-label={WB24.repos}>
      {#each git as p (p.id)}
        <button class="b24chip k" class:on={on(p.id)} role="checkbox" aria-checked={on(p.id)} onclick={() => toggle(p.id)}><ProjectIcon project={p} size={14} /><span class="ell bidi">{p.name}</span>{#if on(p.id)}<Icon name="check" size={12} />{/if}</button>
      {:else}<span class="bsub">{WCH.noRepos}</span>{/each}
    </div>
  </div>
  <p class="snote out bnote">{WB24.reposLevel}</p>
</section>

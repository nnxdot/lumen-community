<script lang="ts">
  // A phone's and a Fold's Run (PANELS-26; PROJECTS.md): from the thread's menu, the project's scripts as rows, each
  // with its whole command; one pressed runs in the thread's terminal page.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import R9Sheet from '../screens/settings/R9Sheet.svelte';
  import { openProjects } from './open.svelte';
  import { runScript, runnable } from './run';
  import { WPJ } from './words-projects';

  let { threadId, onClose }: { threadId: string; onClose: () => void } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(threadId));
  const project = $derived(app.project(s?.projectId));
  const list = $derived(runnable(project?.scripts));
</script>

<R9Sheet title={WPJ.runTitle} {onClose} cls="pjrunsheet">
  {#if list.length}
    <div class="pjrows">
      {#each list as x (x.name)}
        <button class="pjrow k" onclick={() => { onClose(); void runScript(app, threadId, x.name); }}>
          <Icon name={x.setup ? 'refresh-cw' : 'play'} size={18} />
          <span class="pjrt"><b class="ell bidi">{x.setup ? WPJ.runSetupAgain : x.name}</b><code class="mono wrap">{x.command}</code></span>
        </button>
      {/each}
    </div>
  {:else}
    <div class="pjempty">{WPJ.noRun}</div>
  {/if}
  {#if s?.worktree?.port}<p class="pjnote num">{WPJ.runPort(s.worktree.port)}</p>{/if}
  {#if project}<button class="btn out k pjedit" onclick={() => openProjects({ kind: 'scripts', id: project.id })}><Icon name="pencil" size={15} />{WPJ.runEdit}</button>{/if}
</R9Sheet>

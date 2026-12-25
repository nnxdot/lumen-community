<script lang="ts">
  // The Run key at the top of a thread on a computer (PANELS-26; PROJECTS.md): a menu of the project's scripts, each
  // with its whole command, run in the thread's terminal where it can be watched and stopped; the worktree's own port;
  // and Edit the scripts.
  import { DropdownMenu } from 'bits-ui';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import Menu from '../ui/Menu.svelte';
  import { openProjects } from './open.svelte';
  import { runScript, runnable } from './run';
  import { WPJR as WPJ } from './words-run';
  import { keysCss } from './keys-css';

  keysCss();

  let { id }: { id: string } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const project = $derived(app.project(s?.projectId));
  const list = $derived(runnable(project?.scripts));
  const here = $derived(app.layout === 'computer' && app.has('project-scripts') && list.length > 0);
</script>

{#if here && project}
  <Menu label={WPJ.run} tip={WPJ.run} cls="ib k pjrun">
    {#snippet button()}<Icon name="play" />{/snippet}
    <div class="pjrunh">{WPJ.runMenu}</div>
    {#each list as x (x.name)}
      <DropdownMenu.Item class="pi pjri" onSelect={() => runScript(app, id, x.name)}>
        <Icon name={x.setup ? 'refresh-cw' : 'play'} size={15} />
        <span class="pjrt"><b class="ell bidi">{x.setup ? WPJ.runSetupAgain : x.name}</b><code class="mono">{x.command}</code></span>
      </DropdownMenu.Item>
    {/each}
    <DropdownMenu.Separator class="sepr" />
    {#if s?.worktree?.port}<div class="pjrunp num">{WPJ.runPort(s.worktree.port)}</div>{/if}
    <DropdownMenu.Item class="pi" onSelect={() => openProjects({ kind: 'scripts', id: project.id })}><Icon name="pencil" size={15} />{WPJ.runEdit}</DropdownMenu.Item>
  </Menu>
{/if}


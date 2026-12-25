<script lang="ts">
  // The Always Allowed list (SHELL-47; PROJECTS.md): what she answered with "Always in this project", each with what it
  // allows in full and Take back. A grant that can't be seen or taken back matters for safety.
  import { untrack } from 'svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import R9Sheet from '../screens/settings/R9Sheet.svelte';
  import type { ProjectGrant } from '../protocol/types';
  import { WPJ } from './words-projects';

  let { id, onClose }: { id: string; onClose: () => void } = $props();
  const app = useApp();
  const project = $derived(app.project(id));
  let grants = $state<ProjectGrant[] | null>(null);
  let failed = $state('');
  void app.engine.call('project.grants', { id: untrack(() => id) }).then(
    (r) => (grants = r.grants),
    (e) => (failed = e instanceof Error ? e.message : String(e)),
  );
  const ICON = { run: 'terminal', edit: 'pencil', write: 'file-plus', read: 'file-text', fetch: 'globe', other: 'zap', plan: 'list-checks', reach: 'laptop', computer: 'square-mouse-pointer' } as const;
  async function takeBack(g: ProjectGrant) {
    try {
      await app.engine.call('project.grantRemove', { id, tool: g.tool, key: g.key });
      grants = (grants ?? []).filter((x) => !(x.tool === g.tool && x.key === g.key));
      app.say(WPJ.takenBack);
    } catch (e) {
      app.fail(e);
    }
  }
</script>

<R9Sheet title={WPJ.allowedOf(project?.name ?? '')} {onClose} wide cls="pjallowed">
  {#if failed}
    <p class="pjend failed" role="alert"><Icon name="circle-x" size={16} /><span>{failed}</span></p>
  {:else if !grants}
    <p class="pjl quiet">{WPJ.loading}</p>
  {:else if grants.length}
    <p class="pjnote first">{WPJ.allowedHelp}</p>
    <div class="pjlist pjgr">
      {#each grants as g (g.tool + '\n' + g.key)}
        <div class="pjg">
          <span class="pjgt"><Icon name={ICON[g.tool] ?? 'zap'} size={14} />{WPJ.tool(g.tool)}</span>
          <code class="mono wrap">{g.key}</code>
          <button class="btn out sm k" aria-label={WPJ.takeBackOf(g.key)} onclick={() => takeBack(g)}>{WPJ.takeBack}</button>
        </div>
      {/each}
    </div>
  {:else}
    <div class="pjempty"><Icon name="shield-check" size={18} /><span>{WPJ.allowedNone(project?.name ?? '')}</span></div>
  {/if}
  <div class="row pjkeys">
    <span class="sp"></span>
    <button class="btn pri k" onclick={onClose}>{WPJ.done}</button>
  </div>
</R9Sheet>

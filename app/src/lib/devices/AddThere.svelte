<script lang="ts">
  // Adding a project on another computer of the set (SET.md): that computer's folders, browsed from here through
  // the link (set.folders), and the one picked added there (project.add with its machineId). A project belongs to the
  // computer its folder is on.
  import Ask from '../screens/Ask.svelte';
  import Icon from '../ui/Icon.svelte';
  import { useApp } from '../state/context';
  import type { SetFolders } from '../protocol/types';
  import { W } from '../words';
  import { WSETD } from './words-set-devices';

  // onAdded (round 22): told the project added, before onDone (New thread chooses it).
  let { machineId, name, onAdded, onDone }: { machineId: string; name: string; onAdded?: (projectId: string) => void; onDone: () => void } = $props();
  const app = useApp();
  let at = $state<SetFolders | null>(null);
  let busy = $state(false);
  let error = $state<string | null>(null);
  async function go(path?: string) {
    error = null;
    try {
      at = await app.engine.call('set.folders', { machineId, ...(path ? { path } : {}) });
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  void go();
  async function add() {
    if (!at || busy) return;
    busy = true;
    try {
      const r = await app.engine.call('project.add', { path: at.path, machineId });
      app.say(W.projectAdded(r.project.name));
      onAdded?.(r.project.id);
      onDone();
    } catch (e) {
      app.fail(e);
    }
    busy = false;
  }
  const base = (p: string) => p.split(/[\\/]/).filter(Boolean).pop() ?? p;
</script>

<Ask title={WSETD.addThereTitle(name)} yes={at ? WSETD.addThis(base(at.path)) : W.add} wide {busy} disabled={!at} why={WSETD.addThereWait} onYes={add} {onDone}>
  <div class="there" data-there={machineId}>
    {#if at}
      <div class="tp"><span class="cm mono ell">{at.path}</span>{#if at.parent}<button type="button" class="lk k" onclick={() => go(at?.parent)}><Icon name="arrow-up" size={13} />{WSETD.up}</button>{/if}</div>
      <div class="tl">
        {#each at.folders as f (f.path)}
          <button type="button" class="ti k" onclick={() => go(f.path)}><Icon name={f.git ? 'git-branch' : 'folder'} size={14} /><span class="ell bidi">{f.name}</span></button>
        {:else}
          <span class="dim">{WSETD.noFolders}</span>
        {/each}
        {#if at.more}<span class="dim">{WSETD.moreFolders}</span>{/if}
      </div>
    {:else if error}
      <p class="dim" role="alert">{error}</p>
    {:else}
      <p class="dim">{WSETD.loadingFolders(name)}</p>
    {/if}
  </div>
</Ask>

<style>
  .there {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin: 4px 0 14px;
  }
  .tp {
    display: flex;
    gap: 8px;
    align-items: center;
    font-size: 12px;
  }
  .tp .cm {
    flex: 1;
    min-width: 0;
  }
  .tl {
    display: flex;
    flex-direction: column;
    max-height: 280px;
    overflow: auto;
    border: 1px solid var(--color-line);
    border-radius: 8px;
  }
  .ti {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 6px 10px;
    text-align: left;
    font-size: 13px;
    color: var(--color-tx);
  }
  .ti:hover {
    background: var(--color-hov);
  }
  .ti + .ti {
    border-top: 1px solid var(--color-line);
  }
  .dim {
    color: var(--color-m2);
    font-size: 12.5px;
    padding: 6px 10px;
  }
</style>

<script lang="ts">
  // A thread's Memory (MEMORY.md), from its More menu on a computer: how many notes its agent was given, how many
  // were left out, the thread's own switch, and the way to the notes. A phone and a Fold show the same in a sheet.
  import { Dialog } from 'bits-ui';
  import DialogHead from '../../ui/DialogHead.svelte';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { loadMemory, mem, openMemory, setThreadMemory } from '../../state/memory.svelte';
  import { WM } from '../../words-memory';

  let { id, onDone, sheet = false }: { id: string; onDone: () => void; sheet?: boolean } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const pid = $derived(s?.projectId);
  const project = $derived(app.project(pid));
  const m = $derived(pid ? mem(app).memories.get(pid) : undefined);
  const name = $derived(app.agentName(s?.agentId));
  let open = $state(true);
  $effect(() => {
    if (pid) void loadMemory(app, pid);
  });
  function close() {
    open = false;
    onDone();
  }
  function list() {
    const p = pid;
    close();
    if (p) openMemory(app, p);
  }
</script>

{#snippet body()}
  {#if s && project}
    <p class="tmg">{s.memoryGiven !== undefined ? WM.threadGiven(name, s.memoryGiven) : WM.threadNone(name)}{#if s.memoryLeft}{' '}{WM.threadLeft(s.memoryLeft)}{/if}</p>
    {#if m && !m.on}<p class="tmg">{WM.projectOff(project.name)}</p>{/if}
    <div class="card tmsw">
      <button class="fl sw k" role="switch" aria-checked={!s.memoryOff} onclick={() => setThreadMemory(app, id, !!s.memoryOff)}>
        <span class="bx" class:on={!s.memoryOff}>{#if !s.memoryOff}<Icon name="check" size={10} />{/if}</span>
        <span class="swt"><b>{WM.threadSwitch}</b><span>{WM.threadSwitchText}</span></span>
      </button>
    </div>
  {:else}
    <p class="tmg">{WM.noProject}</p>
  {/if}
{/snippet}

{#if sheet}
  {@render body()}
  <div class="two">
    <button class="no k" onclick={close}>{WM.close}</button>
    <button class="yes k" aria-disabled={!project} onclick={() => project && list()}>{WM.openList}</button>
  </div>
{:else}
  <Dialog.Root bind:open onOpenChange={(o) => !o && onDone()}>
    <Dialog.Portal>
      <Dialog.Overlay class="scrim" />
      <Dialog.Content class="dialog ask tmem" aria-describedby={undefined}>
        <DialogHead title={WM.threadTitle} />
        {@render body()}
        <div class="row">
          <button type="button" class="btn out k" onclick={close}>{WM.close}</button>
          <button type="button" class="btn pri k" aria-disabled={!project} onclick={() => project && list()}><Icon name="files" size={14} />{WM.openList}</button>
        </div>
      </Dialog.Content>
    </Dialog.Portal>
  </Dialog.Root>
{/if}

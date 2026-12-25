<script lang="ts">
  // A project's memory (docs/MEMORY.md), under Settings, Projects: its switch, how much of the 8 KB a new conversation
  // is given, the repository's own files, and the notes, each with who wrote it and when, on or off, changed, deleted
  // and moved; Add a note. The same part on a computer, a phone and a Fold.
  import { onMount } from 'svelte';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import NoteDialog from '../memory/NoteDialog.svelte';
  import type { MemoryNote } from '../../protocol/types';
  import { MEMORY } from '../../memory-text';
  import { backToProjects, loadMemory, mem, moveNote, putNote, removeNote, setMemoryOn } from '../../state/memory.svelte';
  import { WM } from '../../words-memory';
  import { W } from '../../words';
  import { age } from '../../time';
  import { DropdownMenu } from 'bits-ui';
  import Menu from '../../ui/Menu.svelte';
  import { W9 } from './words-r9';
  import './r9.css';
  /** A note's text cut at its backticks: [is code, text], so `stable` is drawn as code. A lone backtick stays text. */
  const pieces = (t: string): [boolean, string][] => t.split(/(`[^`\n]+`)/).filter(Boolean).map((x) => (/^`[^`\n]+`$/.test(x) ? [true, x.slice(1, -1)] : [false, x]));

  const app = useApp();
  const store = mem(app);
  const pid = $derived(store.project);
  const project = $derived(app.project(pid ?? undefined));
  const m = $derived(pid ? store.memories.get(pid) : undefined);
  let read = $state(false);
  let adding = $state(false);
  let editing = $state<MemoryNote | null>(null);
  // A long note shows its first 4 lines until Show all (UI-RULES.md 1.7: one note never fills the screen).
  const long = (t: string) => t.length > 280 || t.split('\n').length > 4;
  let whole = $state<Set<string>>(new Set());
  function toggle(id: string) {
    const s = new Set(whole);
    if (s.has(id)) s.delete(id);
    else s.add(id);
    whole = s;
  }
  $effect(() => {
    const p = pid;
    if (!p) return;
    read = false;
    void loadMemory(app, p).then(() => (read = true));
  });
  onMount(() => backToProjects(app));
  const full = $derived((m?.notes.length ?? 0) >= MEMORY.notes);
  const usedPct = $derived(m ? Math.min(100, (m.given.bytes / MEMORY.bytes) * 100) : 0);
  function who(n: MemoryNote) {
    if (n.by === 'person') return WM.byYou;
    return WM.byAgent(app.agentName(n.agentId));
  }
  function thread(n: MemoryNote) {
    const s = n.threadId ? app.shells.get(n.threadId) : undefined;
    return s ? s.title || W.untitled : null;
  }
  function openThread(id: string) {
    app.settingsTab = null;
    app.openRow(id);
  }
</script>

<div class="mem">
  <div class="hdr">
    <button class="lk k mback" onclick={() => (app.settingsTab = 'projects')}><Icon name="chevron-left" size={14} />{WM.back}</button>
  </div>
  {#if !project}
    <div class="emptybox">{WM.noProject}</div>
  {:else}
    <div class="hdr"><h4 class="hd bidi">{WM.title(project.name)}</h4></div>
    {#if m}
      <div class="card">
        <button class="fl sw k" role="switch" aria-checked={m.on} onclick={() => setMemoryOn(app, m.projectId, !m.on)}>
          <span class="bx" class:on={m.on}>{#if m.on}<Icon name="check" size={10} />{/if}</span>
          <span class="swt"><b>{WM.switchOn}</b><span>{WM.switchText}</span></span>
        </button>
        {#if m.on}
        <div class="mused">
          <div class="mu1"><span data-tip={WM.usedTip}>{WM.used(m.given.bytes)}</span><span class="mu2">{WM.given(m.given.notes)}</span></div>
          <div class="bar" role="meter" aria-label={WM.used(m.given.bytes)} aria-valuemin={0} aria-valuemax={MEMORY.bytes} aria-valuenow={m.given.bytes}><b style:width="{usedPct}%"></b></div>
          {#if m.given.left}<p class="mleft">{WM.leftOut(m.given.left)}</p>{/if}
        </div>
        {/if}
      </div>
      {#if !m.on}<p class="snote out">{WM.offText}</p>{/if}
      {#if m.files.length}<p class="snote out mfiles"><Icon name="file" size={14} />{WM.files(m.files)}</p>{/if}

      <div class="hdr">
        <h4 class="hd">{WM.notesHead} <span class="mcnt">{WM.count(m.notes.length)}</span></h4>
        {#if m.notes.length}<button class="btn out k" aria-disabled={full} data-tip={full ? WM.full : undefined} onclick={() => (full ? app.warn(WM.full) : (adding = true))}><Icon name="plus" size={14} />{WM.add}</button>{/if}
      </div>
      {#if m.notes.length}
        <div class="card mnotes">
          {#each m.notes as n, i (n.id)}
            {@const t = thread(n)}
            <div class="mnote" class:off={!n.on}>
              <button class="ib k mon" role="switch" aria-checked={n.on} aria-label={WM.turnOn(n.text.slice(0, 60))} data-tip={n.on ? WM.on : WM.off} onclick={() => putNote(app, { projectId: m.projectId, id: n.id, on: !n.on })}>
                <span class="bx" class:on={n.on}>{#if n.on}<Icon name="check" size={10} />{/if}</span>
              </button>
              <div class="mbody">
                <!-- p12: code in a note is drawn as code, as in a thread; the stored text keeps its backticks. -->
                <p class="mtext bidi" class:clamp={long(n.text) && !whole.has(n.id)}>{#each pieces(n.text) as [code, t], j (j)}{#if code}<code>{t}</code>{:else}{t}{/if}{/each}</p>
                <small class="mmeta">
                  <span>{who(n)}</span>
                  {#if t && n.threadId}<span>·</span><button class="lk k mthr" data-tip={t} onclick={() => n.threadId && openThread(n.threadId)}><span class="ell bidi">{WM.inThread(t)}</span></button>{/if}
                  <span>·</span><span>{age(n.changedAt ?? n.at, app.minute)}</span>
                  {#if n.changedAt}<span>{WM.changed}</span>{/if}
                  {#if long(n.text)}<span>·</span><button class="lk k" aria-expanded={whole.has(n.id)} onclick={() => toggle(n.id)}>{whole.has(n.id) ? WM.showLess : WM.showAll}</button>{/if}
                </small>
              </div>
              <!-- p12: a note's keys show on the row under the mouse (and with the keyboard on it); on a touch screen always. -->
              <span class="mkeys">
                <button class="ib sm k" aria-label="{WM.edit}: {n.text.slice(0, 40)}" data-tip={WM.edit} onclick={() => (editing = n)}><Icon name="pencil" size={14} /></button>
                <button class="ib sm k mdel" aria-label="{WM.remove}: {n.text.slice(0, 40)}" data-tip={WM.remove} onclick={() => removeNote(app, m.projectId, n.id)}><Icon name="x" size={15} /></button>
                <Menu label="{W9.moveNote}: {n.text.slice(0, 40)}" tip={W9.moveNote} cls="ib sm k">
                  {#snippet button()}<Icon name="ellipsis" size={15} />{/snippet}
                  <DropdownMenu.Item class="pi" disabled={i === 0} onSelect={() => moveNote(app, m.projectId, n.id, -1)}><Icon name="chevron-up" size={15} />{WM.up}</DropdownMenu.Item>
                  <DropdownMenu.Item class="pi" disabled={i === m.notes.length - 1} onSelect={() => moveNote(app, m.projectId, n.id, 1)}><Icon name="chevron-down" size={15} />{WM.down}</DropdownMenu.Item>
                </Menu>
              </span>
            </div>
          {/each}
        </div>
      {:else}
        <div class="emptybox mempty">
          <b>{WM.empty}</b>
          <span>{WM.emptyText}</span>
          <button class="btn pri k" onclick={() => (adding = true)}><Icon name="plus" size={14} />{WM.add}</button>
        </div>
      {/if}
    {:else if read}
      <div class="emptybox">{WM.notRead}</div>
    {/if}
  {/if}
</div>

{#if adding && m}
  <NoteDialog title={WM.addTitle} onSave={(text) => putNote(app, { projectId: m.projectId, text }, m.on ? WM.saved : WM.savedOff(project?.name ?? ''))} onDone={() => (adding = false)} />
{/if}
{#if editing && m}
  {@const n = editing}
  <NoteDialog title={WM.editTitle} value={n.text} onSave={(text) => putNote(app, { projectId: m.projectId, id: n.id, text })} onDone={() => (editing = null)} />
{/if}

<script lang="ts">
  import { fields } from './thread/fields.svelte';
  import { titleChange } from '../motion/preferences.svelte';
  // The detail's top bar: the crumb (project, then the thread's title), the keys the page offers, and More.
  // Round 10 (lane r10-thread): on a computer the conversation has no head of its own, so the bar always names the
  // thread, in 13 px semibold, with its state as the small tinted label after it (ThreadState).
  // Rename's and Delete's dialogs load when first asked for (lane fix2: the first script's cap).
  import RowBadges from '../addons/screens/RowBadges.svelte';
  import { addons } from '../addons/screens/live.svelte';
  import { dragRegion } from '../shell/window.svelte';
  // Round 11 (lane r11-bar): the list's key at the bar's left (ListKey), the tools as keys at its right (the pane's
  // `keys`), and More's items grouped in a component of their own, loaded when the menu first opens or the page is idle
  // (bar/MoreItems.svelte).
  import type { Snippet } from 'svelte';
  import HelperHead from './steps/HelperHead.svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import ProjectIcon from '../ui/ProjectIcon.svelte';
  import Menu from '../ui/Menu.svelte';
  import ThreadState from './thread/ThreadState.svelte';
  import StateLabel from '../ui/StateLabel.svelte';
  // Round 26 (lane head, item 34): the list's key is a 32 px bar key with its two states (bar/ListToggle.svelte).
  import ListToggle from './bar/ListToggle.svelte';
  import BoatChip from '../boat/BoatChip.svelte';
  import './bar/r26-head.css';
  import { HeadWork, MoreItems } from '../state/lazy.svelte';
  import { view } from '../state/head.svelte';
  import { W, rowLabel } from '../words';
  import { awayNow } from '../offline/reach';
  import { WC26 } from '../words-r26-composer';
  import { inColumn } from './side/split.svelte';

  let { id, keys, chips = true, list = true, slim = false }: { id: string; keys?: Snippet; chips?: boolean; list?: boolean; slim?: boolean } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const project = $derived(app.project(s?.projectId));
  let renaming = $state(false);
  let deleting = $state(false);
  // A computer has no thread head in the conversation (round 10): the title is always here.
  const titled = $derived(app.layout === 'computer' || view.headIn !== id);
  // Round 26 (item 34, drawing 1-notice-head.html, choice B): a computer's head is two lines, as the Fold's is.
  const two = $derived(app.layout === 'computer');
  // The state as the lists and the Fold's head word it ("Asks to run", "Working", "Failed"), in its colour.
  const label = $derived.by(() => {
    if (!s) return null;
    if (s.run === 'working') return { kind: 'working' as const, word: undefined };
    const l = rowLabel(s.attention.kind, { detail: s.attention.detail, tool: s.attention.tool, addon: s.attention.addon, run: s.run, done: s.done, helpers: s.waitingOn?.agents });
    return l ? { kind: l.kind, word: l.word } : null;
  });
  // Round 26, at the merge (lane composer's 33): while the thread's computer can't be reached (offline/reach.ts) the
  // second line says Offline in place of the thread's state.
  const away = $derived(awayNow(app, id));
  // The list's key: on a computer, in the thread's own bar (not a review's, not a column of Side by Side).
  const column = inColumn();
  // svelte-ignore state_referenced_locally
  const listKey = list && !column;
  // Round 2's chips and menu items, where the engine has those parts. They load while the page is idle after the
  // first paint (lazy.svelte.ts), with a thread or a review, or when More is first pressed, never during the first paint.
  const round2 = $derived(['worktrees', 'pull-requests', 'export', 'forks'].some((f) => app.has(f)) || app.has('paging'));
  let more = $state(false);
  $effect(() => {
    if (round2 && more) void HeadWork.get();
    if (more) void MoreItems.get();
  });
</script>

<!-- The head and its crumb are flex rows: no space between their parts is drawn, so none is written either (round 9:
     each would be a text node, and the 5,000-entry thread's page keeps under 4,000 of them). -->
<div class="dh" class:reading-head={slim} class:dh26={two} class:lsk={listKey && app.layout === 'computer'} data-tauri-drag-region={dragRegion}>{#if listKey && app.layout === 'computer'}<ListToggle />{/if}{#if two
  }<!-- Round 26 (item 34, choice B): two lines, the project's icon at 34 px as the thread's picture, the title, and
       under it the state in its colour and the project (round 27, item 86: the agent's name is no longer here; the
       thread's own head and its message box say who works on it); the dots between them are drawn (r26-head.css). --><div class="crumb c26"
    >{#if fields.project}<ProjectIcon {project} size={34} cls="c26i" />{/if}<span class="c26t"
      ><b class="ell bidi" use:titleChange={[id, s?.title]} class:unt={!s?.title} class:long={(s?.title?.length ?? 0) > 8}>{s?.title || W.untitled}</b
      ><span class="c26s">{#if away}<StateLabel kind="waiting" word={WC26.offline} cls="c26st r10st st-waiting" />{:else if label && (fields.state || s?.run === 'waiting')}<StateLabel kind={label.kind} word={label.word} cls="c26st r10st st-{label.kind}" />{/if}{#if fields.project && project}<span class="ell cp bidi">{project.name}</span>{/if}{#if addons.list.length}<RowBadges {id} />{/if}</span
    ></span></div
  >{:else}<div class="crumb"
  ><!-- While the thread's head is in view it shows the title (POLISH.md 15), so the crumb is only the project. -->{#if fields.project && project
    }<ProjectIcon {project} size={16} /><span class="ell cp bidi">{project.name}</span>{#if titled}<Icon name="chevron-right" size={13} />{/if}{/if
  }{#if titled || !project || !fields.project}<b class="ell" use:titleChange={[id, s?.title]} class:unt={!s?.title} class:long={(s?.title?.length ?? 0) > 8}>{s?.title || W.untitled}</b>{/if}{#if app.layout === 'computer'}<ThreadState {id} />{/if}{#if addons.list.length}<RowBadges {id} />{/if}</div
  >{/if}<BoatChip threadId={id} />{#if chips && round2 && HeadWork.c}<HeadWork.c {id} part="chips" />{/if
  }<HelperHead {id} />{@render keys?.()}<Menu label={W.more} tip={W.more} bind:open={more} popCls="tmore">
    {#snippet button()}<Icon name="ellipsis" />{/snippet}
    <!-- Round 10: the computer and branch, loaded when the menu first opens. -->
    {#await import('./thread/WhereLine.svelte') then M}<M.default {id} />{/await}
    {#if MoreItems.c}<MoreItems.c {id} onRename={() => (renaming = true)} onDelete={() => (deleting = true)} />{/if}
  </Menu></div
>{#if round2 && HeadWork.c}<HeadWork.c {id} part="dialogs" />{/if}{#if renaming}{#await import('./Prompt.svelte') then m}<m.default title={W.renameThread} value={s?.title ?? ''} onDone={(v) => { renaming = false; if (v !== null) void app.rename(id, v); }} />{/await}{/if}{#if deleting}{#await import('./DeleteDialog.svelte') then m}<m.default onDone={(yes) => { deleting = false; if (yes) void app.remove(id); }} />{/await}{/if}

<script lang="ts">
  // Round 28 (item 108, way B: tabs in the bar): a Side by Side tab's menu. The columns have no head of their own, so
  // everything a column's head held is here, drawn in that column's App (this component provides it, so the pieces
  // a thread's bar uses act on the column, not the window): at the top what the head said (the project, the title,
  // the state, the computer and branch, the worktree and pull request chips); then the thread's tools (Terminal, Files,
  // Preview and the add-ons' panes, each lit while open), Run with the project's scripts; Show it alone, Take it out,
  // Move it left and right; and More, with every item the head's More menu had.
  import { DropdownMenu } from 'bits-ui';
  import type { App } from '../../state/app.svelte';
  import { provideApp } from '../../state/context';
  import { HeadWork, MoreItems } from '../../state/lazy.svelte';
  import Icon from '../../ui/Icon.svelte';
  import Kbd from '../../ui/Kbd.svelte';
  import ProjectIcon from '../../ui/ProjectIcon.svelte';
  import StateLabel from '../../ui/StateLabel.svelte';
  import RowBadges from '../../addons/screens/RowBadges.svelte';
  import { addons } from '../../addons/screens/live.svelte';
  import BoatChip from '../../boat/BoatChip.svelte';
  import { byKey } from '../../ui/input';
  import { W, cap, rowLabel } from '../../words';
  import { awayNow } from '../../offline/reach';
  import { WC26 } from '../../words-r26-composer';
  import { toolsOf } from '../bar/tools.svelte';
  import { runnable, runScript } from '../../projects/run';
  import { WPJR } from '../../projects/words-run';
  import { markColumn } from './split.svelte';
  import { tabAsk } from './split-cols.svelte';
  import { WSD } from './words-side';
  import { WS28 } from './words-r28-side';

  let {
    col,
    id,
    anchor,
    open = $bindable(false),
    first,
    last,
    onAlone,
    onOut,
    onMove,
    onShut,
  }: {
    col: App;
    id: string;
    anchor: HTMLElement | undefined;
    open?: boolean;
    first: boolean;
    last: boolean;
    onAlone: () => void;
    onOut: () => void;
    onMove: (by: number) => void;
    onShut: () => void;
  } = $props();
  // svelte-ignore state_referenced_locally
  provideApp(col);
  markColumn();
  // svelte-ignore state_referenced_locally
  const app = col;
  const s = $derived(app.shells.get(id));
  const project = $derived(app.project(s?.projectId));
  const tools = $derived(toolsOf(app, id, true).filter((t) => t.id !== 'side'));
  const scripts = $derived(app.has('project-scripts') ? runnable(project?.scripts) : []);
  const away = $derived(awayNow(app, id));
  const label = $derived.by(() => {
    if (!s) return null;
    if (s.run === 'working') return { kind: 'working' as const, word: undefined };
    const l = rowLabel(s.attention.kind, { detail: s.attention.detail, tool: s.attention.tool, addon: s.attention.addon, run: s.run, done: s.done, helpers: s.waitingOn?.agents });
    return l ? { kind: l.kind, word: l.word } : null;
  });
  const round2 = $derived(['worktrees', 'pull-requests', 'export', 'forks'].some((f) => app.has(f)) || app.has('paging'));
  $effect(() => {
    if (!open) return;
    void MoreItems.get();
    if (round2) void HeadWork.get();
  });
  const subCls = $derived(byKey() ? 'pop still' : 'pop');
</script>

<DropdownMenu.Root bind:open onOpenChange={(v) => !v && onShut()}>
  <DropdownMenu.Portal>
    <DropdownMenu.Content
      class={(byKey() ? 'pop still' : 'pop') + ' tmore sbtm'}
      customAnchor={anchor}
      side="bottom"
      align="start"
      sideOffset={6}
      collisionPadding={8}
      loop
      data-sbtm={id}
      onCloseAutoFocus={(e) => {
        e.preventDefault();
        anchor?.focus({ preventScroll: true });
      }}
    >
      <!-- What the column's head said: its project, title, state and where it runs. -->
      <div class="sbmh">
        <ProjectIcon {project} size={28} />
        <span class="sbmt">
          <b class="ell bidi" class:unt={!s?.title}>{s?.title || W.untitled}</b>
          <span class="sbms">{#if away}<StateLabel kind="waiting" word={WC26.offline} />{:else if label}<StateLabel kind={label.kind} word={label.word} />{/if}{#if project}<span class="ell bidi">{project.name}</span>{/if}</span>
        </span>
      </div>
      {#if app.layout === 'computer'}{#await import('../thread/WhereLine.svelte') then M}<M.default {id} />{/await}{/if}
      <!-- The head's chips: the worktree, the pull request, a boat, an add-on's badges. Pressing one goes where it goes. -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="sbmc" onclick={() => (open = false)}>{#if round2 && HeadWork.c}<HeadWork.c {id} part="chips" />{/if}<BoatChip threadId={id} />{#if addons.list.length}<RowBadges {id} />{/if}</div>

      {#if tools.length}<DropdownMenu.Separator class="sepr" />{/if}
      {#each tools as t (t.id)}
        <DropdownMenu.Item class={t.on ? 'pi sbmon' : 'pi'} data-tool={t.id} aria-checked={t.on} onSelect={t.act}>
          <Icon name={t.icon} />{t.label}<span class="sp"></span>{#if t.count}<b class="sbmn num">{cap(t.count)}</b>{/if}{#if t.id === 'terminal' && t.tip.includes('|')}<Kbd k={t.tip.split('|')[1]} />{/if}
        </DropdownMenu.Item>
      {/each}
      {#if scripts.length && project}
        <DropdownMenu.Sub>
          <DropdownMenu.SubTrigger class="pi sub"><Icon name="play" />{WS28.run}<span class="sp"></span><Icon name="chevron-right" size={14} class="subch" /></DropdownMenu.SubTrigger>
          <DropdownMenu.Portal><DropdownMenu.SubContent class={subCls + ' tmore'} sideOffset={2} collisionPadding={8} loop>
            <div class="pjrunh">{WPJR.runMenu}</div>
            {#each scripts as x (x.name)}
              <DropdownMenu.Item class="pi" onSelect={() => runScript(app, id, x.name)}><Icon name={x.setup ? 'refresh-cw' : 'play'} size={15} /><span class="ell bidi">{x.setup ? WPJR.runSetupAgain : x.name}</span></DropdownMenu.Item>
            {/each}
          </DropdownMenu.SubContent></DropdownMenu.Portal>
        </DropdownMenu.Sub>
      {/if}

      <DropdownMenu.Separator class="sepr" />
      <DropdownMenu.Item class="pi" onSelect={onAlone}><Icon name="arrow-up-right" />{WSD.openAlone}</DropdownMenu.Item>
      <DropdownMenu.Item class="pi" onSelect={onOut}><Icon name="columns-2" />{WSD.takeOut}</DropdownMenu.Item>
      {#if !first}<DropdownMenu.Item class="pi" onSelect={() => onMove(-1)}><Icon name="arrow-left" />{WS28.moveLeft}</DropdownMenu.Item>{/if}
      {#if !last}<DropdownMenu.Item class="pi" onSelect={() => onMove(1)}><Icon name="arrow-right" />{WS28.moveRight}</DropdownMenu.Item>{/if}

      <DropdownMenu.Separator class="sepr" />
      <DropdownMenu.Sub>
        <DropdownMenu.SubTrigger class="pi sub"><Icon name="ellipsis" />{WS28.more}<span class="sp"></span><Icon name="chevron-right" size={14} class="subch" /></DropdownMenu.SubTrigger>
        <DropdownMenu.Portal><DropdownMenu.SubContent class={subCls + ' tmore sbtmm'} sideOffset={2} collisionPadding={8} loop>
          {#if MoreItems.c}<MoreItems.c {id} tools={false} onRename={() => (tabAsk.rename = id)} onDelete={() => (tabAsk.del = id)} />{/if}
        </DropdownMenu.SubContent></DropdownMenu.Portal>
      </DropdownMenu.Sub>
    </DropdownMenu.Content>
  </DropdownMenu.Portal>
</DropdownMenu.Root>

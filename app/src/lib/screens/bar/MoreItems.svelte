<script lang="ts">
  // The thread's More menu on a computer (round 11, lane r11-bar), grouped, top to bottom: the computer and branch; this
  // thread's state (done, snooze, unread, pin, rename, stop); branching off it (fork, side chat, a second opinion with
  // a submenu of the agents the engine offers, a window of its own, a worktree, the repository); sharing and its
  // settings (Share's submenu, usage, memory, Lumen's tools); the tools when the bar folded them in; and Delete alone,
  // last, in red. Every item keeps its key and its feature check. Loaded the first time the menu opens (or while the
  // page is idle), not in the first script. A phone's and a Fold's sheets are their own.
  import { DropdownMenu } from 'bits-ui';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import Kbd from '../../ui/Kbd.svelte';
  import AgentIcon from '../../ui/AgentIcon.svelte';
  import { W } from '../../words';
  import { snoozeTime } from '../../time';
  import { byKey } from '../../ui/input';
  import { exportThread, fork, togglePin, work } from '../../state/work.svelte';
  import { WW } from '../../words-work';
  import { WM } from '../../words-memory';
  import { contextTitle, threadContext } from '../compose/context-controls';
  import { THREAD_USAGE } from '../spend/store.svelte';
  import { openGit, prInLumen } from '../git/links';
  import { GL } from '../git/words-open';
  import { askGist, askOpinion, canOwnWindow, gisted, openOwnWindow, openSideChat, opinionAgents, shareThread } from '../side/side.svelte';
  import { inColumn } from '../side/split.svelte';
  import { WSD } from '../side/words-side';
  import { recentFirst } from './recent-tools';
  import { toolFold, toolsOf } from './tools.svelte';
  import { WB } from './words-bar';
  import { openTerminal } from '../../terminal/pane.svelte';
  import { openPreview, WVP } from '../../preview/open.svelte';
  import { openFiles, WF0 } from '../files/open.svelte';
  import { WT } from '../../words-terminal';
  import { teamViews } from '../../teams/enabled';
  import { openTeams, canOpenTeams } from '../../teams/route.svelte';
  import ComputerRow from '../../computer/ComputerRow.svelte';

  // Round 28 (item 108): `tools` false leaves the tools out: a Side by Side tab's menu lists them itself, above More.
  let { id, onRename, onDelete, tools: withTools = true }: { id: string; onRename: () => void; onDelete: () => void; tools?: boolean } = $props();
  const app = useApp();
  const wk = work(app);
  const column = inColumn();
  const s = $derived(app.shells.get(id));
  const context = $derived(threadContext(app, s));
  const project = $derived(app.project(s?.projectId));
  const working = $derived(s?.run === 'working' || s?.run === 'waiting');
  const others = $derived(opinionAgents(app, s?.agentId, s?.machineId));
  const replied = $derived(app.detail?.id === id && !!app.detail.entries.some((e) => e.type === 'agent' && e.state !== 'working' && e.text.trim()));
  // The tools as items when the bar has folded their keys (true), or has none of its own (undefined: a review's bar,
  // whose More held them before round 11); not while their keys show (false).
  const tools = $derived(withTools && toolFold[id] !== false ? toolsOf(app, id, column) : []);
  const side = $derived(!!s && !s.sideOf);
  // Branching off it.
  const sideChat = $derived(side && app.has('side-chats') && !column);
  const opinion = $derived(side && app.has('second-opinion') && replied);
  const ownWindow = $derived(side && canOwnWindow(app));
  const worktree = $derived(app.has('worktrees') && !s?.worktree && !!project?.isGit);
  const repo = $derived(app.has('branches') && !!project?.isGit);
  const watch = $derived(!!s?.pr && !!project && prInLumen(app, project.id, s.pr.url));
  // Share's submenu: Share…, a secret gist, Copy and Save as Markdown.
  const shares = $derived(side ? (app.has('export') ? 3 : 0) + (app.has('gist') ? 1 : 0) : app.has('export') ? 2 : 0);
  const memory = $derived(app.has('memory') && !!project);
  const subCls = $derived(byKey() ? 'pop still' : 'pop');
</script>

{#if s}
  {#if s.imported}{#await import('../../import/ImportedLabel.svelte') then m}<m.default shell={s} />{/await}{/if}
  <div class="mh">Conversation</div>
  {#if !s.done}
    <DropdownMenu.Item class="pi" onSelect={() => app.markDone(id)}><Icon name="circle-check" />{W.markDone}{#if app.layout === 'computer' && !column}<span class="sp"></span><Kbd k="Ctrl+Shift+E" />{/if}</DropdownMenu.Item>
  {/if}
  {#if s.snoozedUntil}
    <DropdownMenu.Item class="pi" onSelect={() => app.wake(id)}><Icon name="clock" />{W.wake}</DropdownMenu.Item>
  {:else}
    <DropdownMenu.Item class="pi" onSelect={() => app.snooze(id)}><Icon name="clock" />{W.snoozedUntil(snoozeTime(app.minute).words).replace(/^Snoozed/, 'Snooze').replace(/\.$/, '')}</DropdownMenu.Item>
  {/if}
  <DropdownMenu.Item class="pi" onSelect={() => app.markUnread(id)}><Icon name="eye" />{W.markUnread}</DropdownMenu.Item>
  {#if app.has('pin')}<DropdownMenu.Item class="pi" onSelect={() => togglePin(app, id)}><Icon name="pin" />{s.pinned ? WW.unpin : WW.pin}</DropdownMenu.Item>{/if}
  <DropdownMenu.Item class="pi" onSelect={onRename}><Icon name="square-pen" />{W.rename}</DropdownMenu.Item>
  {#if app.has('forks')}<DropdownMenu.Item class="pi" onSelect={() => fork(app, id)}><Icon name="git-fork" />{WW.forkThread}</DropdownMenu.Item>{/if}
  {#if side && !app.client && !app.guest && teamViews && canOpenTeams(app) && app.machine(s?.machineId)?.self && !app.isBot(s?.agentId)}<DropdownMenu.Item class="pi" onSelect={() => openTeams(app, id)}><Icon name="users" />{teamViews.menuLabel}</DropdownMenu.Item>{/if}
  {#if sideChat}<DropdownMenu.Item class="pi" onSelect={() => openSideChat(app, id)}><Icon name="messages-square" />{WSD.sideChat}</DropdownMenu.Item>{/if}
  {#if opinion}
    {#if others.length > 1}
      <DropdownMenu.Sub>
        <DropdownMenu.SubTrigger class="pi sub"><Icon name="users" />{WB.opinion}<span class="sp"></span><Icon name="chevron-right" size={14} class="subch" /></DropdownMenu.SubTrigger>
        <DropdownMenu.Portal><DropdownMenu.SubContent class={subCls} sideOffset={2} collisionPadding={8} loop>
          {#each others as a (a.id)}<DropdownMenu.Item class="pi" onSelect={() => askOpinion(app, id, undefined, a.id)}><AgentIcon agentId={a.id} size={14} />{a.name}</DropdownMenu.Item>{/each}
        </DropdownMenu.SubContent></DropdownMenu.Portal>
      </DropdownMenu.Sub>
    {:else}
      <DropdownMenu.Item class="pi" onSelect={() => askOpinion(app, id, undefined, others[0]?.id)}><Icon name="users" />{others[0] ? WSD.opinionFrom(others[0].name) : WSD.opinionSame(app.agentName(s.agentId))}</DropdownMenu.Item>
    {/if}
  {/if}
  {#if ownWindow}<DropdownMenu.Item class="pi" onSelect={() => openOwnWindow(app, 'thread', id, s?.title || W.untitled)}><Icon name="app-window" />{WSD.newWindow}</DropdownMenu.Item>{/if}
  {#if context || app.has('spend')}<DropdownMenu.Item class="pi" onSelect={() => (app.spend.usageOf = id)}><Icon name="chart-no-axes-column" />{context ? contextTitle(app.has('spend')) : THREAD_USAGE}</DropdownMenu.Item>{/if}
  {#if memory}<DropdownMenu.Item class="pi" onSelect={() => (wk.ask = { id, what: 'memory' })}><Icon name="files" />{WM.threadMenu(s.memoryOff ? undefined : s.memoryGiven)}…</DropdownMenu.Item>{/if}
  {#if app.has('thread-tools')}{#await import('../../tools/ThreadLumen.svelte') then m}<m.default {id} part="menu" />{/await}{/if}
  <!-- r27-computer (76): computer use at the thread's own level unless she says otherwise here. -->
  {#if app.has('computer-use') && s}<ComputerRow threadId={id} level={s.access} />{/if}

  {#if worktree || repo || watch || tools.length || (app.layout !== 'computer' && (app.has('terminal') || app.has('preview') || app.has('files-panel')))}
    <DropdownMenu.Separator class="sepr" />
    <div class="mh">Workspace</div>
  {/if}
  <!-- The tools, when the bar has no room for their keys or no keys of its own (a review's). A Fold's Side by Side cell has no tool keys: its items stay. -->
  {#if app.layout !== 'computer'}
    {#if app.has('terminal')}<DropdownMenu.Item class="pi" onSelect={() => openTerminal(app, id)}><Icon name="terminal" />{WT.openTerminal}</DropdownMenu.Item>{/if}
    {#if app.has('preview')}<DropdownMenu.Item class="pi" onSelect={() => openPreview(app, id)}><Icon name="globe" />{WVP.openPreview}</DropdownMenu.Item>{/if}
    {#if app.has('files-panel')}<DropdownMenu.Item class="pi" onSelect={() => openFiles(app, id)}><Icon name="folder" />{WF0.showFiles}</DropdownMenu.Item>{/if}
  {:else if tools.length}
    {#each recentFirst(tools) as t (t.id)}
      <DropdownMenu.Item class="pi" onSelect={t.act}><Icon name={t.icon} />{t.label}{#if t.id === 'terminal'}<span class="sp"></span><Kbd k={t.tip.split('|')[1]} />{/if}</DropdownMenu.Item>
    {/each}
  {/if}

  {#if worktree}<DropdownMenu.Item class="pi" onSelect={() => (wk.ask = { id, what: 'isolate' })}><Icon name="folder-plus" />{WW.moveToWorktree}…</DropdownMenu.Item>{/if}
  {#if repo && project}<DropdownMenu.Item class="pi" onSelect={() => openGit(app, project.id, { threadId: s?.worktree ? id : undefined })}><Icon name="git-branch" />{GL.repo}</DropdownMenu.Item>{/if}
  {#if watch && project}<DropdownMenu.Item class="pi" onSelect={() => s?.pr && openGit(app, project.id, { tab: 'prs', item: { k: 'pr', n: s.pr.number }, watch: true })}><Icon name="eye" />{s.prWatch ? GL.watching(s.prWatch.number) : GL.watch}</DropdownMenu.Item>{/if}

  {#if shares}
    <DropdownMenu.Separator class="sepr" />
    <div class="mh">Sharing</div>
  {/if}
  {#if shares > 1}
    <DropdownMenu.Sub>
      <DropdownMenu.SubTrigger class="pi sub"><Icon name="share-2" />{WB.share}<span class="sp"></span><Icon name="chevron-right" size={14} class="subch" /></DropdownMenu.SubTrigger>
      <DropdownMenu.Portal><DropdownMenu.SubContent class={subCls} sideOffset={2} collisionPadding={8} loop>
        {#if side && app.has('export')}<DropdownMenu.Item class="pi" onSelect={() => shareThread(app, id)}><Icon name="share-2" />{WSD.share}</DropdownMenu.Item>{/if}
        {#if side && app.has('gist')}<DropdownMenu.Item class="pi" onSelect={() => askGist(app, id)}><Icon name="link" />{gisted.has(id) ? WSD.gistAgain : WSD.gist}</DropdownMenu.Item>{/if}
        {#if app.has('export')}
          <DropdownMenu.Item class="pi" onSelect={() => exportThread(app, id, 'copy')}><Icon name="copy" />{WW.copyMd}</DropdownMenu.Item>
          <DropdownMenu.Item class="pi" onSelect={() => exportThread(app, id, 'save')}><Icon name="file" />{WW.exportMd}</DropdownMenu.Item>
        {/if}
      </DropdownMenu.SubContent></DropdownMenu.Portal>
    </DropdownMenu.Sub>
  {:else if shares === 1}
    <DropdownMenu.Item class="pi" onSelect={() => askGist(app, id)}><Icon name="link" />{gisted.has(id) ? WSD.gistAgain : WSD.gist}</DropdownMenu.Item>
  {/if}
  <DropdownMenu.Separator class="sepr" />
  {#if working}
    <DropdownMenu.Item class="pi" onSelect={() => app.stop(id)}><Icon name="square" />{W.stopAgent(app.agentName(s.agentId))}</DropdownMenu.Item>
  {/if}

  <DropdownMenu.Item class="pi red" onSelect={onDelete}><Icon name="x" />{W.delete}…</DropdownMenu.Item>
{/if}

<script lang="ts">
  import { inboxScopes } from '../inbox/scopes';
  import { WI } from '../words-inbox';
  import { listDensity, setDensity, type Density } from '../inbox/density.svelte';
  import { openGit, prInLumen } from '../screens/git/links';
  import { GL } from '../screens/git/words-open';
  import { markAllDone, markAllRead } from './actions';
  // The sheets a phone and a Fold raise from the bottom: the scope of a request, the inbox's More and Filter, New
  // thread, a thread's More, a review's Comment and Finish, and Forget this computer. Each rises in 400 ms with its
  // scrim, is dragged down to close with the scrim following, and leaves in 240 ms.
  import { useApp } from '../state/context';
  import type { RequestPending, Scope } from '../protocol/types';
  import Icon from '../ui/Icon.svelte';
  import GroupSheet from '../inbox/GroupSheet.svelte';
  import Face from '../ui/Face.svelte';
  import AgentIcon from '../ui/AgentIcon.svelte';
  import BotLabel from '../ui/BotLabel.svelte';
  import LeftWord from '../screens/LeftWord.svelte';
  import ReachBars from '../ui/ReachBars.svelte';
  import Prompt from '../screens/Prompt.svelte';
  import DeleteDialog from '../screens/DeleteDialog.svelte';
  import Ask from '../screens/Ask.svelte';
  import { leave, scrimIn, sheet as sheetAction } from './gesture';
  import { snoozeTime } from '../time';
  import { W } from '../words';
  import { WR26 } from '../words-r26-inbox';
  import { machineIcon } from '../inbox/computers';
  import { WP } from '../words-phone';
  import type { Shell } from '../shell/types';
  import type { GitWhat } from '../screens/GitAsk.svelte';
  import { SheetGit } from '../state/lazy.svelte';
  import { CommandMenu } from '../state/lazy.svelte';
  // Round 2's actions, loaded when one is chosen.
  const work = () => import('../state/work.svelte');
  const exportThread = (...a: Parameters<typeof import('../state/work.svelte').exportThread>) => work().then((m) => m.exportThread(...a));
  const fork = (...a: Parameters<typeof import('../state/work.svelte').fork>) => work().then((m) => m.fork(...a));
  const togglePin = (...a: Parameters<typeof import('../state/work.svelte').togglePin>) => work().then((m) => m.togglePin(...a));
  import { WW } from '../words-work';
  import { recentFirst, usedTool } from '../screens/bar/recent-tools';
  import { openTerminal } from '../terminal/pane.svelte';
  import { openPreview, WVP } from '../preview/open.svelte';
  import { openFiles, WF0 } from '../screens/files/open.svelte';
  import { WT } from '../words-terminal';
  import { WM } from '../words-memory';
  import ThreadMemory from '../screens/memory/ThreadMemory.svelte';
  import { UsageView } from '../state/usage.svelte';
  import { WU } from '../words-usage';
  import PReviewFiles from './PReviewFiles.svelte';
  import { openFind } from '../newthread/find.svelte';
  import { WN } from '../words-newthread';
  import { contextTitle, threadContext } from '../screens/compose/context-controls';
  import { THREAD_USAGE } from '../screens/spend/store.svelte';
  import { openProjects } from '../projects/open.svelte';
  import { WPJ0 } from '../projects/words-first';
  import SheetProjects from '../places/SheetProjects.svelte';
  import { WRC } from '../tools/words-reach-computers';

  let { shell, onLeave }: { shell?: Shell; onLeave?: (why: 'forgot' | 'removed' | 'unpaired' | 'demo') => void } = $props();
  const app = useApp();
  // The "is writing" pill's sheet (POLISH.md 71): its part comes with the pill (already loaded once the pill shows).
  let Now = $state.raw<{ c: typeof import('../screens/WritingNow.svelte').default; WE: typeof import('../words-effects').WE } | null>(null);
  $effect(() => {
    if (app.sheet === 'writing' && !Now) void Promise.all([import('../screens/WritingNow.svelte'), import('../words-effects')]).then(([a, w]) => (Now = { c: a.default, WE: w.WE }));
  });
  const id = $derived(app.sel);
  const s = $derived(id ? app.shells.get(id) : undefined);
  const context = $derived(threadContext(app, s));
  const pd = $derived(id && app.detail?.id === id ? (app.detail.pending.find((p) => p.type === 'request') as RequestPending | undefined) : undefined);
  const project = $derived(app.project(s?.projectId));
  const rv = $derived(id && app.review?.threadId === id ? app.review : null);
  let scrim: HTMLElement | undefined = $state();
  let body: HTMLElement | undefined = $state();
  let renaming = $state(false);
  let deleting = $state(false);
  let note = $state('');
  let asking = $state<GitWhat | null>(null);
  $effect(() => {
    if (asking) void SheetGit.get();
    if (app.sheet === 'usage') void UsageView.get();
  });
  let askId = $state('');
  // A dialog one of Lumen's slash commands asked for (/merge, /commit, /undo…) in the composer of a phone's thread:
  // drawn here, as the computer's top bar draws it there. The work module is already loaded by then.
  let wk = $state.raw<ReturnType<typeof import('../state/work.svelte').work> | null>(null);
  let undoing = $state('');
  $effect(() => {
    if (app.detail && !wk) void work().then((m) => (wk = m.work(app)));
  });
  $effect(() => {
    const a = wk?.ask;
    if (!a || !wk) return;
    wk.ask = null;
    if (a.what === 'undo') undoing = a.id;
    else if (a.what === 'memory') app.openSheet('memory');
    else {
      askId = a.id;
      asking = a.what;
    }
  });
  function lastWithCheckpoint(tid: string) {
    const es = app.detail?.id === tid ? app.detail.entries : [];
    for (let i = es.length - 1; i >= 0; i--) {
      const e = es[i];
      if (e.type === 'user' && e.checkpoint) return e.id;
    }
    return undefined;
  }
  function ask(w: GitWhat) {
    if (!s) return;
    askId = s.id;
    close();
    asking = w;
  }
  const wt = $derived(app.has('worktrees') && !!s?.worktree);
  const git = $derived(wt || (app.has('git') && !!project?.isGit));
  const label = $derived(
    ({ scope: W.allowFor, more: W.inbox, filter: W.showIn, finish: WP.finishTitle, tmore: W.more, comment: W.comment, forget: WP.forget, usage: WU.card, rvfiles: WP.filesChanged } as Record<string, string>)[app.sheet ?? ''] ?? '',
  );

  // The body scrolls when its content is taller than the sheet; then a mouse drags the sheet by its top, and a finger
  // anywhere (round 15: the list at its top hands a downward drag to the sheet, phone/gesture.ts).
  // Round 26 (lane pop, the Fold's C3): rows that come after the sheet is up (the add-ons' rows, a list that loads)
  // grow its content, not its body once the sheet stands at its full height, so its rows are watched too, and each row
  // added: a body taller than the sheet is always known to scroll.
  $effect(() => {
    void app.sheet;
    const b = body;
    if (!b) return;
    const check = () => b.classList.toggle('scrolls', b.scrollHeight > b.clientHeight + 1);
    const ro = new ResizeObserver(check);
    const watch = () => {
      ro.disconnect();
      ro.observe(b);
      for (const c of b.children) ro.observe(c);
      check();
    };
    const mo = new MutationObserver(watch);
    mo.observe(b, { childList: true });
    watch();
    return () => {
      ro.disconnect();
      mo.disconnect();
    };
  });
  $effect(() => {
    if (app.sheet === 'comment') note = rv?.note ?? '';
  });
  const close = () => app.closeSheet();
  function pickScope(x: Scope) {
    if (id) app.scope.set(id, x);
    close();
  }
  // r22-reach: a reach request's reaches (once, this thread, always for the computer, read only) in its own words.
  const scopes = $derived((pd?.scopes ?? ['once']).filter((x): x is Scope => x === 'once' || x === 'thread' || x === 'project' || (!!pd?.reach && (x === 'computer' || x === 'read'))));
  function opt(x: Scope): readonly string[] {
    const r = pd?.reach;
    if (r) return x === 'thread' ? WRC.scope.thread(r.computer) : x === 'computer' ? WRC.scope.computer(r.computer) : x === 'read' ? WRC.scope.read() : WRC.scope.once(r.agentName ?? r.agentId ?? '', r.computer, r.action);
    return x === 'project' ? W.scope.project(project?.name) : x === 'thread' ? W.scope.thread : W.scope.once;
  }
  async function forget() {
    close();
    try {
      await shell?.forget();
    } catch {
      /* forgotten on this side all the same */
    }
    app.say(WP.forgot(app.machineName));
    onLeave?.('forgot');
  }
  function after(fn: () => unknown) {
    close();
    void fn();
  }
</script>

{#if app.sheet}
  <button class="pscrim" bind:this={scrim} aria-label={W.cancel} tabindex="-1" onclick={close} in:scrimIn out:leave={{ kind: 'scrim' }}></button>
  <div class="sheet" role="dialog" aria-modal="true" aria-label={label} use:sheetAction={{ onClose: close, scrim: () => scrim, back: false }} out:leave={{ kind: 'sheet' }}>
    <span class="grab" aria-hidden="true"></span>
    {#if app.sheet === 'scope'}
      <h5>{WP.allowWhat(pd?.command ?? pd?.path ?? pd?.url ?? s?.attention.detail ?? '')}</h5>
      <div class="sb" bind:this={body} role="radiogroup" aria-label={W.allowFor}>
        {#each scopes as x (x)}
          {@const [b, sub] = opt(x)}
          {@const on = (id && app.scope.get(id)) === x || (!(id && app.scope.get(id)) && x === 'once')}
          <button class="opt k reachy" class:on role="radio" aria-checked={on} onclick={() => pickScope(x)}><span class="r"></span><span><b>{b}</b>{sub}</span><ReachBars scope={x} /></button>
        {/each}
      </div>
    {:else if app.sheet === 'more'}
      <h5>{W.inbox}</h5>
      <div class="sb" bind:this={body}>
        <button class="mrow k" onclick={() => after(() => markAllRead(app))}><Icon name="check" size={15} />{WP.markAllRead}</button>
        <button class="mrow k" onclick={() => after(() => markAllDone(app))}><Icon name="circle-check" size={15} />{WP.markAllDone}</button>
        {#if app.has('search')}<button class="mrow k" onclick={() => after(async () => { await CommandMenu.get(); app.menu = true; })}><Icon name="search" size={15} />{WW.searchThreads}</button>{/if}
        {#if app.has('project-new')}<button class="mrow k" onclick={() => after(() => openProjects({ kind: 'new' }))}><Icon name="folder-plus" size={15} />{WPJ0.addProject}</button>{/if}
        {#await import('../addons/screens/AddonRows.svelte') then m}<m.default threadId={null} onPick={close} />{/await}
        <button class="mrow k" onclick={() => after(() => app.openSettings())}><Icon name="settings" size={15} />{W.settings}</button>
        <!-- Round 23 (Sam's 9): the list's density on this device. -->
        <h6 class="sgh">{WI.density}</h6>
        {#each [['comfortable', WI.comfortable, WI.comfortableHelp], ['compact', WI.compact, WI.compactHelp]] as [v, l, h] (v)}
          <button class="mrow k" role="menuitemradio" aria-checked={listDensity.v === v} data-density={v} onclick={() => after(() => setDensity(v as Density))}><span class="ell">{l}</span><span class="mrh ell">{h}</span>{#if listDensity.v === v}<Icon name="check" size={15} class="tick" />{/if}</button>
        {/each}
      </div>
    {:else if app.sheet === 'filter'}
      <h5>{W.showIn}</h5>
      <div class="sb" bind:this={body}>
        {#if app.nav === 'inbox'}
          <div role="group" aria-label="Conversations">
            {#each inboxScopes as scope}
              <button class="mrow k" data-inbox-scope={scope} aria-pressed={app.inboxScope === scope} onclick={() => after(() => app.setInboxScope(scope))}>
                <span class="ell">{scope}</span>
                {#if app.inboxScope === scope}<Icon name="check" size={15} class="tick" />{/if}
              </button>
            {/each}
          </div>
        {/if}
        <SheetProjects {after} />
        <!-- As the computer's menu (the owner's fault 2): the machines under "On", so with no project the sheet still
             holds something to pick, and a heading only over rows. -->
        {#if app.machines.length}
          <!-- Round 26, at the merge (lane inbox's need, Sam's 8): a computer chosen here filters the list she is on,
               as on a computer, under "Computer" with "All computers" first when there is more than one. -->
          <h6 class="sgh">{app.machines.length > 1 ? WR26.computer : W.on}</h6>
          {#if app.machines.length > 1}<button class="mrow k" onclick={() => after(() => app.filter && 'machineId' in app.filter && app.setFilter(null, app.nav === 'machines' ? 'inbox' : app.nav))}><Icon name="monitor" size={18} /><span class="ell">{WR26.allComputers}</span></button>{/if}
          {#each app.machines as m (m.id)}
            <button class="mrow k" onclick={() => after(() => app.setFilter({ machineId: m.id }, app.nav === 'machines' ? 'inbox' : app.nav))}><Icon name={machineIcon(m)} size={18} /><span class="ell bidi">{m.name}</span>{#if app.machines.length > 1}<i class="r26dot" class:on={m.online}></i>{/if}</button>
          {/each}
        {:else if !app.projects.length}
          <div class="mrow">{W.noProjects}</div>
        {/if}
        {#if app.filter}
          <button class="mrow k" onclick={() => after(() => app.setNav(app.nav === 'machines' ? 'inbox' : app.nav))}><Icon name="x" size={15} />{W.everything}</button>
        {/if}
        <GroupSheet {after} />
      </div>
    {:else if app.sheet === 'finish' && s}
      {@const count = rv?.comments.size ?? 0}
      {@const [sendB, sendS] = WP.finishSend(app.agentName(s.agentId), count)}
      <h5>{WP.finishTitle}</h5>
      <div class="sb" bind:this={body}>
        <button class="opt k" aria-disabled={!count && !rv?.note.trim()} onclick={() => (count || rv?.note.trim() ? after(() => rv?.send()) : app.warn(WP.finishWhy))}><span class="r"></span><span><b>{sendB}</b>{sendS}</span></button>
        {#if !s.done}<button class="opt k" onclick={() => after(() => app.markDone(s.id))}><span class="r"></span><span><b>{WP.finishDone[0]}</b>{WP.finishDone[1]}</span></button>{/if}
        {#if git}
          {#if wt}<button class="opt k" onclick={() => ask('merge')}><span class="r"></span><span><b>{WW.merge}</b>{WW.mergeShort(project?.name)}</span></button>{/if}
          <button class="opt k" aria-disabled={!s.change} onclick={() => s.change && ask('commit')}><span class="r"></span><span><b>{WW.commit}</b>{WW.commitWhere(s.worktree?.branch ?? project?.branch ?? '')}</span></button>
          <button class="mrow k" onclick={() => ask('push')}><Icon name="arrow-up" size={15} />{WW.push}</button>
          {#if app.has('pull-requests') && !s.pr}<button class="mrow k" onclick={() => ask('pr')}><Icon name="git-pull-request" size={15} />{WW.openPr}</button>{/if}
          {#if wt}<button class="mrow red k" onclick={() => ask('discard')}><Icon name="x" size={15} />{WW.discard}</button>{/if}
        {/if}
      </div>
    {:else if app.sheet === 'rvfiles' && app.review}
      <h5>{WP.filesChanged}</h5>
      <div class="sb" bind:this={body}><PReviewFiles rv={app.review} onPick={close} /></div>
    {:else if app.sheet === 'comment' && s}
      <h5>{W.comment}</h5>
      <div class="sb" bind:this={body}>
        <textarea class="sta" bind:value={note} rows="3" aria-label={W.comment} placeholder={WP.commentPick}></textarea>
        <div class="two">
          <button class="no k" onclick={close}>{W.cancel}</button>
          <button class="yes k" aria-disabled={!note.trim()} onclick={() => { if (rv) rv.note = note; close(); if (note.trim()) app.say(W.commentAdded(app.agentName(s.agentId))); }}>{W.comment}</button>
        </div>
      </div>
    {:else if app.sheet === 'tmore' && s}
      {@const workspace = recentFirst([
        { id:'terminal', enabled:app.has('terminal'), icon:'terminal', label:WT.terminal, run:() => openTerminal(app, s.id) },
        { id:'scripts', enabled:app.has('project-scripts') && project?.scripts?.length, icon:'play', label:WPJ0.runScript, run:() => openProjects({ kind:'run', threadId:s.id }) },
        { id:'preview', enabled:app.has('preview'), icon:'globe', label:WVP.preview, run:() => openPreview(app, s.id) },
        { id:'files', enabled:app.has('files-panel'), icon:'folder', label:WF0.files, run:() => openFiles(app, s.id) },
      ].filter(t => t.enabled))}
      <h5 class="ell" class:unt={!s.title}>{s.title || W.untitled}</h5>
      <div class="sb" bind:this={body}>
        <h6 class="sgh">Conversation</h6>
        {#if !s.done}<button class="mrow k" onclick={() => after(() => app.markDone(s.id))}><Icon name="circle-check" size={15} />{W.markDone}</button>{/if}
        {#if s.snoozedUntil}
          <button class="mrow k" onclick={() => after(() => app.wake(s.id))}><Icon name="clock" size={15} />{W.wake}</button>
        {:else}
          <button class="mrow k" onclick={() => after(() => app.snooze(s.id))}><Icon name="clock" size={15} />{W.snoozedUntil(snoozeTime(app.minute).words).replace(/^Snoozed/, 'Snooze').replace(/\.$/, '')}</button>
        {/if}
        <button class="mrow k" onclick={() => after(() => app.markUnread(s.id))}><Icon name="eye" size={15} />{W.markUnread}</button>
        <button class="mrow k" onclick={() => { close(); renaming = true; }}><Icon name="square-pen" size={15} />{W.rename}</button>
        <button class="mrow k" onclick={() => after(() => openFind(s.id))}><Icon name="search" size={15} />{WN.find}</button>
        {#if app.has('pin')}<button class="mrow k" onclick={() => after(() => togglePin(app, s.id))}><Icon name="pin" size={15} />{s.pinned ? WW.unpin : WW.pin}</button>{/if}
        {#if context || app.has('spend')}<button class="mrow k" onclick={() => after(() => (app.spend.usageOf = s.id))}><Icon name="sliders-horizontal" size={15} />{context ? contextTitle(app.has('spend')) : THREAD_USAGE}</button>{/if}
        {#if app.has('forks')}<button class="mrow k" onclick={() => after(() => fork(app, s.id))}><Icon name="git-branch" size={15} />{WW.forkThread}</button>{/if}
        {#if app.has('memory') && project}<button class="mrow k" onclick={() => app.openSheet('memory')}><Icon name="files" size={15} />{WM.threadMenu(s.memoryOff ? undefined : s.memoryGiven)}</button>{/if}
        {#if app.has('thread-tools')}{#await import('../tools/ThreadLumen.svelte') then m}<m.default id={s.id} part="row" onPick={close} />{/await}{/if}
        {#await import('../screens/side/SideRows.svelte') then m}<m.default id={s.id} section="conversation" onPick={close} />{/await}
        {#if workspace.length || project?.isGit || s.pr}<h6 class="sgh">Workspace</h6>{/if}
        {#each workspace as tool (tool.id)}
          <button class="mrow k" onclick={() => after(() => { usedTool(tool.id); tool.run(); })}><Icon name={tool.icon} size={15} />{tool.label}</button>
        {/each}
        <!-- GITHUB.md: the project's Repository place, and watching the thread's pull request. -->
        {#if app.has('branches') && project?.isGit}<button class="mrow k" onclick={() => after(() => openGit(app, project.id, { threadId: s.worktree ? s.id : undefined }))}><Icon name="git-branch" size={15} />{GL.repo}</button>{/if}
        {#if s.pr && project && prInLumen(app, project.id, s.pr.url)}<button class="mrow k" onclick={() => after(() => s.pr && openGit(app, project.id, { tab: 'prs', item: { k: 'pr', n: s.pr.number }, watch: true }))}><Icon name="eye" size={15} />{s.prWatch ? GL.watching(s.prWatch.number) : GL.watch}</button>{/if}
        {#if app.has('worktrees') && !s.worktree && project?.isGit}<button class="mrow k" onclick={() => ask('isolate')}><Icon name="folder-plus" size={15} />{WW.moveToWorktree}</button>{/if}
        {#await import('../addons/screens/AddonRows.svelte') then m}<m.default threadId={s.id} onPick={close} />{/await}
        {#if app.has('export') || (app.has('gist') && !s.sideOf)}<h6 class="sgh">Sharing</h6>{/if}
        {#await import('../screens/side/SideRows.svelte') then m}<m.default id={s.id} section="sharing" onPick={close} />{/await}
        {#if app.has('export')}
          <button class="mrow k" onclick={() => after(() => exportThread(app, s.id, 'save'))}><Icon name="file" size={15} />{WW.exportMd}</button>
          <button class="mrow k" onclick={() => after(() => exportThread(app, s.id, 'copy'))}><Icon name="copy" size={15} />{WW.copyMd}</button>
        {/if}
        <div class="sepr"></div>
        {#if s.run === 'working' || s.run === 'waiting'}
          <button class="mrow red k" onclick={() => after(() => app.stop(s.id))}><Icon name="square" size={15} />{W.stopAgent(app.agentName(s.agentId))}</button>
        {/if}
        <button class="mrow red k" onclick={() => { close(); deleting = true; }}><Icon name="x" size={15} />{W.delete}</button>
      </div>
    {:else if app.sheet === 'writing' && s && Now}
      <h5 class="ell">{Now.WE.pillOpen(app.agentName(s.agentId))}</h5>
      <div class="sb" bind:this={body}><Now.c id={s.id} onClose={close} onStop={() => after(() => app.stop(s.id))} /></div>
    {:else if app.sheet === 'memory' && s}
      <h5>{WM.threadTitle}</h5>
      <div class="sb tmem" bind:this={body}>
        <ThreadMemory id={s.id} sheet onDone={close} />
      </div>
    {:else if app.sheet === 'usage'}
      <h5>{WU.card}</h5>
      <div class="sb" bind:this={body}>{#if UsageView.c}<UsageView.c sheet />{/if}</div>
    {:else if app.sheet === 'forget' && app.demo}
      <h5>{WP.leaveDemoAsk}</h5>
      <div class="sb" bind:this={body}>
        <p class="mrowd">{WP.leaveDemoText}</p>
        <div class="two">
          <button class="no k" onclick={close}>{W.cancel}</button>
          <button class="yes k" onclick={() => { close(); onLeave?.('demo'); }}>{WP.leaveDemo}</button>
        </div>
      </div>
    {:else if app.sheet === 'forget'}
      <h5>{WP.forgetAsk}</h5>
      <div class="sb" bind:this={body}>
        <p class="mrowd">{WP.forgetText(app.machineName || app.machines.find((m) => m.self)?.name || '')}</p>
        <div class="two">
          <button class="no k" onclick={close}>{W.cancel}</button>
          <button class="yes k" onclick={forget}>{WP.forget}</button>
        </div>
      </div>
    {/if}
  </div>
{/if}
{#if asking && askId && SheetGit.c}
  <SheetGit.c id={askId} what={asking} files={app.review?.threadId === askId ? (app.review.review?.files ?? []) : []} onDone={() => (asking = null)} />
{/if}
{#if undoing}
  <Ask title={WW.undoAsk} text={WW.undoText(app.agentName(app.shells.get(undoing)?.agentId))} yes={WW.undoKey} onYes={() => { const tid = undoing, e = lastWithCheckpoint(undoing); undoing = ''; if (e) void work().then((m) => m.undoTo(app, tid, e)); else app.warn(WW.nothingToUndo); }} onDone={() => (undoing = '')} />
{/if}
{#if renaming && s}
  <Prompt title={W.renameThread} value={s.title} onDone={(v) => { renaming = false; if (v !== null) void app.rename(s.id, v); }} />
{/if}
{#if deleting && s}
  <DeleteDialog onDone={(yes) => { deleting = false; if (yes) { const sid = s.id; void app.remove(sid); if (app.phone) while (app.pstack.length) app.popPage(); } }} />
{/if}

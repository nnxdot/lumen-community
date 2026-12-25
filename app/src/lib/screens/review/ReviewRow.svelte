<script lang="ts">
  // Round 28 (lane review, Sam's 111; drawing r28-notes/30b-review.html): one row of the Review page, drawn as the
  // GitHub pages' list rows: its state icon, its title, one small line (the status in colour, where, when), its one
  // action (on hover, and always on the top row), and whose it is at the end. It opens in place with only what is
  // needed to act: a pull request's failing checks (the PR page's own checks list) with Fix and Open pull request, an
  // advisory's version to move to, an issue's message for a new thread.
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import AgentPic from '../../ui/AgentPic.svelte';
  import GhAvatar from '../git/GhAvatar.svelte';
  import { age } from '../../time';
  import { openLink } from '../../state/link';
  import { WRV } from '../../words-r28-review';
  import { fixMessage, type Row } from './rows';
  import { rv } from './board.svelte';
  import StartBox from './StartBox.svelte';

  let { r, top = false, touch = false, onPage }: { r: Row; top?: boolean; touch?: boolean; onPage?: (r: Row) => void } = $props();
  const app = useApp();
  const open = $derived(rv.open === r.key);
  const agentName = $derived(r.agentId ? app.agentName(r.agentId) : '');
  // A row with nothing more to show opens what it names at once (a thread ready to look at).
  const opens = $derived(r.kind !== 'ready');

  // A thread's conversation, or (view 'review') its changes: the thread's own review, files by folder, J and K, asked
  // for as its "Review the changes" asks, so a ready thread opens on its changes on every device.
  function openThread(id: string, view: 'thread' | 'review' = 'thread') {
    if (view === 'thread') return void (app.layout === 'computer' ? app.openThread(id) : app.pushPage(id, 'thread'));
    // Opened by a click or a tap: its files take the list's place (round 9), even where the app had moved onto the
    // thread by itself before (a Fold's first page) and the files had kept the list. Her choice now, not the app's.
    if (app.movedOn === id) app.movedOn = null;
    if (app.phone) app.pushPage(id, 'item');
    app.toItem(id);
    if (!app.phone && app.review?.threadId === id) app.review.filesOn = true;
  }
  function toggle() {
    if (!opens) return void openThread(r.threadId!, 'review');
    rv.start = null;
    rv.open = open ? null : r.key;
  }
  async function fix() {
    if (r.pr && r.threadId) {
      const sent = await app.send(r.threadId, fixMessage(r));
      if (sent !== false) app.say(WRV.sent(agentName));
      return openThread(r.threadId);
    }
    // No thread made it: a new one, its words written for her.
    rv.open = r.key;
    rv.start = r.key;
  }
  const page = () => (onPage ? onPage(r) : r.pr && openLink(r.pr.url));
  // The one action, by what the row is.
  const action = $derived.by((): { label: string; run: () => void } | null => {
    if (r.kind === 'ready') return { label: WRV.seeChanges, run: () => openThread(r.threadId!, 'review') };
    if (r.threadId && (r.kind === 'issue' || r.kind === 'alert')) return { label: WRV.openThread, run: () => openThread(r.threadId!) };
    if (r.pr) {
      if (r.pr.why === 'agent' && r.pr.checks === 'failing' && r.threadId) return { label: WRV.fixWith(agentName), run: fix };
      if (r.pr.why === 'asked') return { label: WRV.reviewIt, run: page };
      return { label: WRV.openPr, run: page };
    }
    if (r.issue) return { label: WRV.startThread, run: fix };
    if (r.alert) return { label: WRV.fixWithAgent, run: fix };
    return null;
  });
  const stop = (f: () => void) => (e: MouseEvent) => {
    e.stopPropagation();
    f();
  };
</script>

<li class="rvi" class:top class:open class:arrive={rv.came.has(r.key)} data-row={r.key}>
  <!-- The whole row opens it; its title is the key a keyboard reaches. -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="ghrow rvrow" class:touch onclick={toggle}>
    <span class="ghst rv-{r.ink}" aria-hidden="true"><Icon name={r.icon} size={15} /></span>
    <span class="ghrt">
      <button class="rvt k" aria-expanded={opens ? open : undefined} onclick={stop(toggle)}><span class="ghrtt bidi">{r.title}</span></button>
      <small class="ell" class:alert-status={r.kind === 'alert'}><b class="rvs rv-{r.tone}">{#if r.onIt}<AgentPic agentId={r.onIt} size={11} />{/if}{r.status}</b>{#if r.place}{' · '}<span class="bidi">{r.place}</span>{/if}{' · '}{age(r.at, app.minute)}</small>
    </span>
    {#if action && !open}<span class="rvact"><button class="btn sm k {top ? 'pri' : 'out'}" onclick={stop(action.run)}>{action.label}</button></span>{/if}
    <span class="rvface">{#if r.agentId}<AgentPic agentId={r.agentId} size={18} />{:else if r.login}<GhAvatar login={r.login} size={20} />{/if}</span>
  </div>
  {#if open}
    <div class="rvx" class:touch>
      {#if rv.start === r.key || (r.issue && !r.threadId)}
        <StartBox {r} />
      {:else if r.pr}
        {#if r.pr.failing?.length}
          <div class="glist rvlist">
            {#each r.pr.failing as c, i (i)}
              <div class="glr"><span class="gck ck-failing"><Icon name="circle-x" size={15} /></span><span class="gcn ell"><b>{c.name}</b>{#if c.workflow}<span class="tm">{' · '}{c.workflow}</span>{/if}</span>{#if c.url}<button class="ib sm k" aria-label={WRV.openPr} data-tip={c.url} onclick={() => openLink(c.url!)}><Icon name="external-link" size={14} /></button>{/if}</div>
            {/each}
          </div>
        {/if}
        <div class="gkeys rvkeys">
          {#if r.threadId && r.pr.why === 'agent'}<button class="btn pri k" onclick={fix}><Icon name="bot" size={15} />{WRV.fixWith(agentName)}</button>{/if}
          <button class="btn {r.threadId && r.pr.why === 'agent' ? 'out' : 'pri'} k" onclick={page}>{r.pr.why === 'asked' ? WRV.reviewIt : WRV.openPr}</button>
          {#if r.threadId && r.pr.why === 'agent'}<span class="sp"></span><span class="rvq">{WRV.goesBack(agentName)}</span>{/if}
        </div>
      {:else if r.alert}
        {@const a = r.alert}
        <div class="glist rvlist">
          <div class="glr">
            <span class="gck {a.kind === 'secret' || a.level === 'critical' ? 'ck-failing' : 'ck-pending'}"><Icon name={r.icon} size={15} /></span>
            <span class="gcn ell">{#if a.package}<b class="mono">{a.package}</b> {a.range ?? ''}{#if a.fixedIn}{' → '}<b class="mono">{a.fixedIn}</b>{/if}{:else}<b>{a.title}</b>{/if}</span>
            {#if a.path}<span class="tm ell rvpath">{a.path}</span>{/if}
          </div>
        </div>
        <div class="gkeys rvkeys">
          {#if r.threadId}<button class="btn pri k" onclick={() => openThread(r.threadId!)}>{WRV.openThread}</button>{:else}<button class="btn pri k" onclick={fix}><Icon name="bot" size={15} />{WRV.fixWithAgent}</button>{/if}
          <button class="btn out k" onclick={() => openLink(a.url)}>{a.kind === 'dependabot' ? WRV.openAdvisory : WRV.openAlert}</button>
        </div>
      {:else if r.issue}
        <div class="gkeys rvkeys">
          <button class="btn pri k" onclick={() => openThread(r.threadId!)}>{WRV.openThread}</button>
          <button class="btn out k" onclick={() => openLink(r.issue!.url)}>{WRV.openIssue}</button>
        </div>
      {/if}
    </div>
  {/if}
</li>

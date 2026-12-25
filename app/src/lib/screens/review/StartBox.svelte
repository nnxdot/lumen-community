<script lang="ts">
  // Round 28 (lane review, Sam's 111): an issue or an alert becomes a thread, in place. A short message is written for
  // her; she changes it, the project or the agent, then starts. The thread starts as New thread starts one (her
  // default access, the agent's own model), the row is tied to it (`review.link`) and then reads "<agent> on it".
  import { DropdownMenu } from 'bits-ui';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import Menu from '../../ui/Menu.svelte';
  import AgentPic from '../../ui/AgentPic.svelte';
  import ProjectIcon from '../../ui/ProjectIcon.svelte';
  import { WRV } from '../../words-r28-review';
  import { fixMessage, type Row } from './rows';
  import { loadBoard, pages, rv } from './board.svelte';

  let { r }: { r: Row } = $props();
  const app = useApp();
  // svelte-ignore state_referenced_locally
  let text = $state(fixMessage(r));
  // svelte-ignore state_referenced_locally
  const fromRow = r.issue?.projectId ?? r.alert?.projectId;
  let projectId = $state<string | undefined>(fromRow ?? undefined);
  const ready = (a?: { installed: boolean; problem?: unknown }) => !!a && a.installed && !a.problem;
  const agents = $derived(app.agents.filter(ready));
  const pref = app.agent(app.settings?.defaultAgent);
  let agentId = $state<string>((ready(pref) ? pref?.id : app.agents.find(ready)?.id) ?? '');
  const project = $derived(projectId ? app.project(projectId) : undefined);
  let busy = $state(false);

  async function start() {
    if (busy || !text.trim() || !agentId) return;
    busy = true;
    try {
      const { threadId } = await app.engine.threadCreate({
        ...(projectId ? { projectId } : {}),
        agentId,
        ...app.startsWith(agentId),
        access: app.settings?.defaultAccess ?? 'acceptEdits',
        text: text.trim(),
      });
      const link = r.issue
        ? { repo: r.issue.repo, kind: 'issue' as const, number: r.issue.number, threadId }
        : { repo: r.alert!.repo, kind: 'alert' as const, number: r.alert!.number, alert: r.alert!.kind, threadId };
      await app.engine.call('review.link', link);
      // The row says who is on it at once; the board read again ties it there too.
      if (rv.board) {
        if (r.issue && pages.extra) pages.extra = { ...pages.extra, issues: pages.extra.issues.map((x) => (x === r.issue ? { ...x, threadId } : x)) };
        else if (r.issue) rv.board = { ...rv.board, issues: rv.board.issues.map((x) => (x === r.issue ? { ...x, threadId } : x)) };
        else rv.board = { ...rv.board, alerts: rv.board.alerts.map((x) => (x === r.alert ? { ...x, threadId } : x)) };
      }
      rv.open = null;
      rv.start = null;
      app.say(WRV.started(app.agentName(agentId)));
      void loadBoard(app);
    } catch (e) {
      app.fail(e);
    } finally {
      busy = false;
    }
  }
  function keydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) {
      e.preventDefault();
      void start();
    }
  }
</script>

<div class="rvstart">
  <textarea class="rvmsg" rows="3" aria-label={WRV.message} bind:value={text} onkeydown={keydown}></textarea>
  <div class="gkeys rvkeys">
    <Menu label={WRV.project} cls="btn out sm k rvpick" align="start">
      {#snippet button()}{#if project}<ProjectIcon {project} size={15} />{:else}<Icon name="folder" size={14} />{/if}<span class="ell bidi">{project?.name ?? WRV.noProject}</span><Icon name="chevron-down" size={12} />{/snippet}
      {#each app.projects as p (p.id)}
        <DropdownMenu.Item class="pi" onSelect={() => (projectId = p.id)}><ProjectIcon project={p} size={16} /><span class="ell bidi">{p.name}</span><span class="sp"></span>{#if projectId === p.id}<Icon name="check" size={14} class="tick" />{/if}</DropdownMenu.Item>
      {/each}
    </Menu>
    <Menu label={WRV.agent} cls="btn out sm k rvpick" align="start">
      {#snippet button()}{#if agentId}<AgentPic {agentId} size={14} />{/if}<span class="ell">{app.agentName(agentId)}</span><Icon name="chevron-down" size={12} />{/snippet}
      {#each agents as a (a.id)}
        <DropdownMenu.Item class="pi" onSelect={() => (agentId = a.id)}><AgentPic agentId={a.id} size={16} /><span class="ell">{a.name}</span><span class="sp"></span>{#if agentId === a.id}<Icon name="check" size={14} class="tick" />{/if}</DropdownMenu.Item>
      {/each}
    </Menu>
    <span class="sp"></span>
    <button class="btn pri k" aria-disabled={busy || !text.trim() || !agentId} onclick={start}><Icon name="square-pen" size={15} />{WRV.startThread}</button>
  </div>
</div>

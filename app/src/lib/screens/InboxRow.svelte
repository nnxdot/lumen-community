<script lang="ts">
  import Daybreak from '../ui/Daybreak.svelte';
  import { titleChange } from '../motion/preferences.svelte';
  // One row of a computer's list. It reads its shell's fields directly, so an event that changes one field redraws
  // only that. Round 10 (lane r10-list; locked-2026-11-26/locked-dark.png): two lines. At the left the state's mark in
  // a 26 px circle tinted with its colour (shield: asks to run; speech: asks you; branch: ready for review; cross:
  // failed; round 14 (lane solar, the comet): running or working, the agent's colour at 15% with its icon (code while
  // it runs a command, the pen while it writes) and the comet round it, still under reduced motion and off screen; tick: finished or
  // done; a dot: idle), the height of both lines. Line one:
  // the title, then the time in one column at the right (amber "waiting 6m" while it waits on her). Line two: the
  // state as a coloured word and the rest (RowLine, as before), and at the right the project's name (not in Threads,
  // where rows sit under their project) and the agent's mark (a bot's face). A row with no state says where it runs.
  // Unread: a 6 px blue dot in the left margin and a bold title. Chosen: a soft fill. Everything a row did stays: its
  // menu, picking several, pin, its quick actions where the time is, a working row's beam, changing in place.
  import { useApp } from '../state/context';
  import AgentPic from '../ui/AgentPic.svelte';
  import Icon from '../ui/Icon.svelte';
  import { RowActs } from '../state/lazy.svelte';
  import RowLine from './RowLine.svelte';
  import RowBadges from '../addons/screens/RowBadges.svelte';
  import BoatRowMark from '../boat/BoatRowMark.svelte';
  import { addons } from '../addons/screens/live.svelte';
  import Beam from '../ui/Beam.svelte';
  import Comet from '../ui/Comet.svelte';
  import { workMark } from '../work-mark.svelte';
  import { cometColour } from '../ui/comet';
  import { FROM_SCHEDULE } from '../schedules/store.svelte';
  import { age, duration } from '../time';
  import { W, dot, n0, rowLabel } from '../words';
  import { WLB } from './words-labels';
  import { picked, pickClick } from '../state/pick.svelte';
  import { projectFace } from '../phone/row-mark';
  import { QUIET_KINDS, WI } from '../words-inbox';
  import { listDensity } from '../inbox/density.svelte';
  import '../inbox/inbox-r23.css';
  import '../inbox/groups.css';
  import { awayMachine, machineIcon } from '../inbox/computers';
  import { WR26 } from '../words-r26-inbox';

  // qa: the row is under the pointer or has keyboard focus, so it shows its quick actions (ListColumn tells it).
  // project: the project's name shows at the right of the second line (false in Threads, under the project's head).
  let { id, selected, arrive = false, qa = false, project: showProject = true }: { id: string; selected: boolean; arrive?: boolean; qa?: boolean; project?: boolean } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const name = $derived(app.agentName(s?.agentId));
  const project = $derived(app.project(s?.projectId));
  const machine = $derived(app.machine(s?.machineId));
  // Round 26 (Sam's 8): a thread on a computer other than the one in use carries that computer's mark on its icon's
  // corner, its tip the computer's name; with one computer, none.
  const away = $derived(awayMachine(app.machines, machine));
  const live = $derived(s?.run === 'working');
  const kind = $derived(s?.attention.kind ?? 'none');
  const elapsed = $derived(s?.attention.kind === 'working' && s.attention.startedAt ? duration(app.now - s.attention.startedAt).replace(/\.\ds$/, 's') : undefined);
  const lab = $derived(s ? rowLabel(kind, { detail: s.attention.detail, tool: s.attention.tool, addon: s.attention.addon, files: s.change?.files, elapsed, run: s.run, done: s.done, helpers: s.waitingOn?.agents, step: s.attention.step }) : null);
  const when = $derived(s ? age(kind === 'none' ? s.updatedAt : s.attention.at, app.minute) : '');
  // A request or a question waiting for the person (17).
  const waiting = $derived(!!s && !s.done && (kind === 'request' || kind === 'question'));
  // SET.md: a thread on a computer of the set that can't be reached says so.
  const where = $derived(dot(project?.name, machine?.name, machine && !machine.self && !machine.online ? W.offline : undefined));
  // The state's mark and its colour, from the same label the second line shows.
  const MARK: Record<string, [string, string]> = {
    request: ['shield-alert', 'amber'],
    waiting: ['shield-alert', 'amber'],
    question: ['message-square', 'ask'],
    review: ['git-pull-request', 'green'],
    failure: ['circle-x', 'red'],
    finished: ['circle-check', 'grey'],
    done: ['circle-check', 'grey'],
  };
  const mark = $derived(live || lab?.kind === 'running' || lab?.kind === 'working' ? 'ring' : lab ? (MARK[lab.kind]?.[0] ?? 'dot') : 'dot');
  const tone = $derived(mark === 'ring' ? 'work' : lab ? (MARK[lab.kind]?.[1] ?? 'grey') : 'grey');
  // Round 22: the project's own icon in the circle where it has one, a point for the states that need her.
  const face = $derived(projectFace(project?.icon ? app.projectIconUrl(project) : undefined, { icon: mark, tone }));
  const unread = $derived(!!s?.unread && !s.done);
  // Round 23 (Sam's 1): a finished row's last line takes the room; one with no line says where it runs.
  const line = $derived(!!lab && !(QUIET_KINDS.has(lab.kind) && !lab.rest));
  // Round 23 (Sam's 9): one line a thread, kept per device.
  const cpt = $derived(listDensity.v === 'compact');
  const cc = $derived(cometColour(s?.agentId, !!s && app.isBot(s.agentId)));
  // 54: the row is changing in place; RowLine's old line fades while the new one comes in.
  let sw = $state(false);
  $effect(() => {
    if (live) sw = false;
  });
</script>

{#if s}
  <div class="irw" class:qon={qa && !!RowActs.c} data-id={id} data-far={machine && !machine.self && !machine.online ? '' : undefined}>
    <button
      class="ir r10 r23 k"
      class:cpt
      class:sel={selected}
      class:un={unread}
      class:arrive class:pin-landing={arrive && s.pinned}
      class:sw
      class:pk9={picked.has(id)}
      role="option"
      aria-selected={picked.size ? picked.has(id) : selected}
      tabindex={selected ? 0 : -1}
      data-id={id}
      data-cx="t:{id}"
      data-mark={mark}
      onclick={(e) => pickClick(app, id, e) || app.select(id)}
      ondblclick={() => app.openThread(id)}
    >
      {#if unread}<span class="u" aria-label={WLB.unread}></span>{/if}
      {#if !cpt}<span class="rc rt-{tone}" class:rpj={!!face} style:--rc-c={mark === 'ring' ? cc : undefined} aria-hidden="true">{#if face}<img class="rpi" src={face.src} alt="" draggable="false" />{#if face.ring && !(live && workMark.line)}<Comet {live} colour={cc} />{/if}{#if face.point}<i class="rpt rt-{face.point}"></i>{/if}{:else if mark === 'ring'}<Icon name={lab?.kind === 'running' ? 'terminal' : 'pencil'} size={14} />{#if !(live && workMark.line)}<Comet {live} colour={cc} />{/if}{:else if mark === 'dot'}<i class="ridle"></i>{:else}<Icon name={mark} size={14} />{#if sw && !workMark.line}<Comet colour={cc} out />{/if}{/if}{#if away}<i class="r26dev" data-tip={WR26.onComputer(away.name)}><Icon name={machineIcon(away)} size={11} /></i>{/if}</span>{/if}
      <span class="t">
        <span class="ell" use:titleChange={[id, s.title]} class:unt={!s.title}>{s.title || W.untitled}</span><Daybreak model={s.model} compact />
        <!-- Round 26 (Sam's 31): in the Inbox a pinned thread stays in its state's group, with a pin beside its title;
             the Threads list's Pinned group says it there. -->
        {#if s.pinned && app.inboxScope !== 'All'}<Icon name="pin" size={12} class="r26pin" />{/if}
        {#if away && cpt}<Icon name={machineIcon(away)} size={12} class="r26pin" />{/if}
        {#if away}<span class="sr">{WR26.onComputer(away.name)}</span>{/if}
        {#if s.pinned}<!-- Round 23 (Sam's 12): the Pinned group's heading says it; the row says it to a screen reader. --><span class="sr">{W.pinned}</span>{/if}
        {#if s.scheduleId}<Icon name="calendar-clock" size={13} class="pin" /><span class="sr">{FROM_SCHEDULE}</span>{/if}
        {#if picked.has(id)}<Icon name="circle-check" size={15} class="pk9i" />{/if}
      </span>
      <!-- Round 23 (Sam's 4): the agent's mark beside the time, so the right edge is one column. -->
      <span class="a" class:wt={waiting}>{#if !elapsed || !lab || !line}{waiting && !cpt ? W.waitingFor(when) : when}{/if}<span class="ragt" role="img" aria-label={showProject && project ? `${name} · ${project.name}` : name} title={showProject && project ? project.name : undefined}><AgentPic agentId={s.agentId} size={14} face="machine" /></span></span>
      <span class="s ell"><BoatRowMark threadId={id} />{#if lab && line}<RowLine {lab} quiet onswap={() => (sw = true)} />{#if kind === 'review' && s.change && !s.done}{' '}<span class="ad">+{n0(s.change.add)}</span> <span class="rm">−{n0(s.change.del)}</span>{/if}{:else}<span class="rwh">{where}</span>{/if}</span>
      {#if s.pr || s.tags?.length || addons.list.length}<span class="m">
        {#if s.pr}<span class="prm" class:ok={s.pr.checks === 'passing'} class:bad={s.pr.checks === 'failing'}>{W.prRow(s.pr.number, s.pr.checks)}</span>{/if}
        {#if s.tags?.length}<span class="tg9 ell">{s.tags.map((t) => '#' + t).join(' ')}</span>{/if}
        {#if addons.list.length}<RowBadges {id} />{/if}
      </span>{/if}
    </button>{#if live && workMark.line}<Beam size="line" active colour={cc} />{/if}{#if qa && RowActs.c}<RowActs.c {id} focusable={selected} />{/if}
  </div>
{/if}

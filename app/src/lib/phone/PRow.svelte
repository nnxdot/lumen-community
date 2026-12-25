<script lang="ts">
  import Daybreak from '../ui/Daybreak.svelte';
  import { titleChange } from '../motion/preferences.svelte';
  // One row of a phone's or a Fold's list. It reads its shell's fields directly, so an event that changes one field
  // redraws only that. It swipes: right for Done, left for Snooze. Round 14 (Sam's 13, drawing r14-major/m-pinbox.png):
  // the computer's row language at a finger's sizes. Two lines, never three. At the left the state's mark in a 36 px
  // circle tinted with its colour (shield: asks to run; speech: asks you; branch: ready for review; cross: failed; a
  // ring of the oil while it runs or works; tick: finished or done; a dot when idle), the height of both lines. Line
  // one: the title, then the time ("waiting 6m" in amber while it waits on her). Line two: the state as a coloured word
  // and the rest, cut at one line; at its right the agent's small mark (a bot's face). Unread: a dot in the margin and
  // a bold title. Everything the row did stays: picking several, pin, a schedule's mark, a working row's beam, the
  // label changing in place, tags and a pull request after the line.
  import { useApp } from '../state/context';
  import RowBadges from '../addons/screens/RowBadges.svelte';
  import BoatRowMark from '../boat/BoatRowMark.svelte';
  import { addons } from '../addons/screens/live.svelte';
  import AgentPic from '../ui/AgentPic.svelte';
  import Icon from '../ui/Icon.svelte';
  import RowLine from '../screens/RowLine.svelte';
  import Beam from '../ui/Beam.svelte';
  import Comet from '../ui/Comet.svelte';
  import { workMark } from '../work-mark.svelte';
  import { cometColour } from '../ui/comet';
  import { FROM_SCHEDULE } from '../schedules/store.svelte';
  import { age, duration } from '../time';
  import { W, dot, rowLabel } from '../words';
  import { WP } from '../words-phone';
  import { W14 } from './words-r14';
  import { archive, canArchive } from '../filing/actions';
  import { WF } from '../words-filing';
  import { swipe } from './gesture';
  import { picked, pickClick } from '../state/pick.svelte';
  import { markOf, projectFace } from './row-mark';
  import { QUIET_KINDS, WI } from '../words-inbox';
  import { listDensity } from '../inbox/density.svelte';
  import { togglePin } from '../state/work.svelte';
  import '../inbox/inbox-r23.css';
  import '../inbox/groups.css';
  import { awayMachine, machineIcon } from '../inbox/computers';
  import { WR26 } from '../words-r26-inbox';

  let { id, selected = false, arrive = false }: { id: string; selected?: boolean; arrive?: boolean } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const name = $derived(app.agentName(s?.agentId));
  const live = $derived(s?.run === 'working');
  const project = $derived(app.project(s?.projectId));
  const machine = $derived(app.machine(s?.machineId));
  // Round 26 (Sam's 8): a thread on another computer than the one in use carries its mark on the icon's corner.
  const away = $derived(awayMachine(app.machines, machine));
  const kind = $derived(s?.attention.kind ?? 'none');
  const elapsed = $derived(s?.attention.kind === 'working' && s.attention.startedAt ? duration(app.now - s.attention.startedAt).replace(/\.\ds$/, 's') : undefined);
  const lab = $derived(s ? rowLabel(kind, { detail: s.attention.detail, tool: s.attention.tool, addon: s.attention.addon, files: s.change?.files, elapsed, run: s.run, done: s.done, helpers: s.waitingOn?.agents, step: s.attention.step }) : null);
  const when = $derived(s ? age(kind === 'none' ? s.updatedAt : s.attention.at, app.minute) : '');
  const waiting = $derived(!!s && !s.done && (kind === 'request' || kind === 'question'));
  // A row with no state says where it runs, as a computer's does.
  const where = $derived(dot(project?.name, machine?.name, machine && !machine.self && !machine.online ? W.offline : undefined));
  const m = $derived(markOf(lab?.kind, live));
  // Round 22: the project's own icon in the circle where it has one, a point for the states that need her.
  const face = $derived(projectFace(project?.icon ? app.projectIconUrl(project) : undefined, m));
  // Round 14 (lane solar's comet, joined): a working row's circle is the agent's colour with its icon and the comet.
  const cc = $derived(cometColour(s?.agentId, !!s && app.isBot(s.agentId)));
  const unread = $derived(!!s?.unread && !s.done);
  // Round 23 (Sam's 1): a finished row's last line takes the room; one with no line says where it runs.
  const line = $derived(!!lab && !(QUIET_KINDS.has(lab.kind) && !lab.rest));
  // Round 23 (Sam's 9): one line a thread, kept per device.
  const cpt = $derived(listDensity.v === 'compact');
  // Keep the normal Snooze flick. Only a deliberate deep drag can archive.
  const opts = $derived({
    onDone: () => app.markDone(id),
    onArchive: !app.guest && app.has('archive') && !picked.size && !s?.archived && canArchive(app, id)
      ? () => archive(app, [id]) : undefined,
    onSnooze: () => app.snooze(id),
    ...(app.has('pin') ? { onPin: () => void togglePin(app, id), pinned: !!s?.pinned } : {}),
    words: { done: WP.swipeDone, snooze: WP.swipeSnooze, pin: s?.pinned ? WI.swipeUnpin : WI.swipePin },
  });
  // 54: the row is changing in place; RowLine's old line fades while the new one comes in, and the ring fades out.
  let sw = $state(false);
  $effect(() => {
    if (live) sw = false;
  });
</script>

{#if s}
  <div class="prw">
    <button class="pr r14 r23 k" class:cpt class:sel={selected} class:un={unread} class:arrive class:pin-landing={arrive && s.pinned} class:sw class:pk9={picked.has(id)} data-k={id} data-cx="t:{id}" data-mark={m.icon} aria-current={selected ? 'true' : undefined} aria-pressed={picked.size ? picked.has(id) : undefined} onclick={(e) => pickClick(app, id, e) || app.openRow(id)} use:swipe={opts}>
      {#if unread}<span class="u" aria-label={W14.unread}></span>{/if}
      {#if !cpt}<span class="rc rt-{m.tone}" class:rpj={!!face} style:--rc-c={m.icon === 'ring' ? cc : undefined} aria-hidden="true">{#if face}<img class="rpi" src={face.src} alt="" draggable="false" />{#if face.ring && !(live && workMark.line)}<Comet {live} colour={cc} />{/if}{#if face.point}<i class="rpt rt-{face.point}"></i>{/if}{:else if m.icon === 'ring'}<Icon name={lab?.kind === 'running' ? 'terminal' : 'pencil'} size={16} />{#if !(live && workMark.line)}<Comet {live} colour={cc} />{/if}{:else if m.icon === 'dot'}<i class="ridle"></i>{:else}<Icon name={m.icon} size={16} />{#if sw && !workMark.line}<Comet colour={cc} out />{/if}{/if}{#if away}<i class="r26dev"><Icon name={machineIcon(away)} size={12} /></i>{/if}</span>{/if}
      <span class="t">
        <span class="ell" use:titleChange={[id, s.title]} class:unt={!s.title}>{s.title || W.untitled}</span><Daybreak model={s.model} compact />
        <!-- Round 26 (Sam's 31): in the Inbox a pinned thread stays in its state's group, with a pin beside its title. -->
        {#if s.pinned && app.inboxScope !== 'All'}<Icon name="pin" size={13} class="r26pin" />{/if}
        {#if away && cpt}<Icon name={machineIcon(away)} size={13} class="r26pin" />{/if}
        {#if away}<span class="sr">{WR26.onComputer(away.name)}</span>{/if}
        {#if s.pinned}<!-- Round 23 (Sam's 12): the Pinned group's heading says it; the row says it to a screen reader. --><span class="sr">{W.pinned}</span>{/if}
        {#if s.scheduleId}<Icon name="calendar-clock" size={13} class="pin" /><span class="sr">{FROM_SCHEDULE}</span>{/if}
        {#if picked.has(id)}<Icon name="circle-check" size={16} class="pk9i" />{/if}
      </span>
      <!-- Round 23 (Sam's 4): the agent's mark beside the time, so the right edge is one column. -->
      <span class="a" class:wt={waiting}>{#if !elapsed || !lab || !line}<span class:waiting-time={waiting && !cpt}>{waiting && !cpt ? W.waitingFor(when) : when}</span>{/if}<span class="ragt" role="img" aria-label={name}><AgentPic agentId={s.agentId} size={15} face="machine" /></span></span>
      <span class="s">{#if waiting && !cpt}<span class="waiting-status">{W.waitingFor(when)}</span>{/if}<BoatRowMark threadId={id} />{#if addons.list.length}<RowBadges {id} />{/if}{#if lab && line}<RowLine {lab} quiet onswap={() => (sw = true)} />{:else}<span class="rwh">{where}</span>{/if}{#if s.tags?.length}{' '}<span class="tg9">{s.tags.map((t) => '#' + t).join(' ')}</span>{/if}{#if s.pr}{' '}<span class="prm" class:ok={s.pr.checks === 'passing'} class:bad={s.pr.checks === 'failing'}>· {W.prRow(s.pr.number, s.pr.checks)}</span>{/if}</span>
    </button>{#if live && workMark.line}<Beam size="line" active colour={cc} />{/if}
    {#if opts.onArchive}<span class="archive-hint" aria-hidden="true">{WF.archive}<Icon name="archive" size={20} /></span>{/if}
  </div>
{/if}

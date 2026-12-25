<script lang="ts">
  // Inbox zero, said once (round 9; drawings polish10-computer p3 and polish10-phone p5): beside the list on a computer
  // and on the Fold's right page, where the list itself keeps only its quiet line and what was done today. Lumen's mark
  // (56 px, still), the title, a sentence, the day's figures and what is still working as rows that open. The figure
  // "done today" is the count of the list's own "Done today" rows (state/day.svelte.ts), "still working" the count of
  // the rows below it, and "failed" shows only when a thread failed today and is not done. It rises in when it came
  // after the last item (POLISH.md 57), never by a key.
  import { useApp } from '../state/context';
  import Mark from '../ui/Mark.svelte';
  import Icon from '../ui/Icon.svelte';
  import ListPicture from '../ui/ListPicture.svelte';
  import { cometColour } from '../ui/comet';
  import { W, n0, subline } from '../words';
  import { WL } from '../words-lists';
  import { WF } from '../words-filing';
  import { age } from '../time';
  import { doneFigure, today } from '../state/day.svelte';

  let { fold = false }: { fold?: boolean } = $props();
  const app = useApp();
  const live = $derived(app.all.filter((id) => app.shells.get(id)?.run === 'working'));
  const done = $derived(doneFigure(app));
  const failed = $derived(today.t?.failed ?? 0);
</script>

<div class="z9" class:fold class:in={today.arrive}>
  <Mark size={56} class="z9m" />
  <h2 class="z9t">{fold ? W.zeroTitle : W.zeroDetailTitle}</h2>
  {#if !fold}<p class="z9s">{WF.zeroSentence}</p>{/if}
  <div class="z9f" role="group" aria-label={W.zeroTitle}>
    {#if done !== null}<span class="g"><b class="num">{n0(done)}</b>{WL.dayDone}</span>{/if}
    <span><b class="num">{n0(live.length)}</b>{WL.dayWorking}</span>
    {#if failed > 0}<span class="r"><b class="num">{n0(failed)}</b>{WL.dayFailed}</span>{/if}
  </div>
  {#if fold}<p class="z9s">{W.zeroText}</p>{/if}
  {#if live.length}
    <h4 class="z9h">{W.stillWorkingHead}</h4>
    <div class="z9c">
      {#each live.slice(0, 20) as id (id)}
        {@const s = app.shells.get(id)}
        {#if s}
          <button class="z9r k" data-cx="t:{id}" onclick={() => (app.layout === 'computer' ? app.select(id, 'thread') : app.openRow(id))}>
            <ListPicture project={app.project(s.projectId)} live seed={'z' + id} box={fold ? 40 : 34} bot={app.isBot(s.agentId) ? app.face(s.agentId) : undefined} colour={cometColour(s.agentId, app.isBot(s.agentId))} icon={s.attention.kind === 'working' && s.attention.detail ? 'terminal' : 'pencil'} />
            <span class="z9rt">
              <b class="ell bidi">{s.title || W.untitled}</b>
              <span class="ell">{subline(s.attention.kind, app.agentName(s.agentId), { detail: s.attention.detail, tool: s.attention.tool, addon: s.attention.addon, run: s.run })}</span>
            </span>
            <span class="z9a num">{age(s.attention.kind === 'none' ? s.updatedAt : s.attention.at, app.minute)}</span>
            <Icon name="chevron-right" size={16} />
          </button>
        {/if}
      {/each}
    </div>
  {/if}
  {#if !app.guest}
    <button class="btn pri k z9k" onclick={() => app.startNew()}><Icon name="plus" size={15} />{W.newThread}</button>
  {/if}
  <button class="btn out k z9k" onclick={() => app.setInboxScope('All')}><Icon name="message-square-text" size={15} />{W.seeAll}</button>
</div>

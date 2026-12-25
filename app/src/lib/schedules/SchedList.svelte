<script lang="ts">
  // The schedules as a list: each one's name, when in words, its next run, its last run and how it ended, and its
  // switch. A schedule worth a look carries a dot. Empty: what a schedule is, in words.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import ProjectIcon from '../ui/ProjectIcon.svelte';
  import { RUN_TONE, WS, dayTime, runWords, whenWords } from '../words-schedules';
  import { pause } from './act';
  import SchedBy from '../bots/channels/SchedBy.svelte';

  let { compact = false }: { compact?: boolean } = $props();
  const app = useApp();
  const sc = app.schedules;
  const rows = $derived(sc.list ?? []);
</script>

<div class="schl" class:compact role="list" aria-label={WS.title}>
  {#each rows as s (s.id)}
    {@const p = app.project(s.projectId)}
    <div class="schr" role="listitem" class:on={sc.sel === s.id} class:off={!s.on}>
      <button class="schb k" aria-current={sc.sel === s.id ? 'true' : undefined} onclick={() => (sc.sel = s.id)}>
        <span class="schi" aria-hidden="true">{#if p}<ProjectIcon project={p} size={22} />{:else}<Icon name="calendar-clock" size={17} />{/if}</span>
        <span class="scht ell bidi">{s.name}{#if s.look}<i class="schdot" aria-label={WS.look[s.look]}></i>{/if}</span>
        <span class="schw ell">{whenWords(s.when)}{#if s.by !== 'person' || s.botId}<span class="sep" aria-hidden="true">·</span><SchedBy {s} />{/if}</span>
        <span class="schn ell">
          {#if !s.on}{s.offWhy ? WS.offWhy[s.offWhy].split('.')[0] : WS.off}{:else if sc.paused}{WS.paused}{:else if s.nextAt}{WS.next(dayTime(s.nextAt, app.minute))}{:else}{WS.noNext}{/if}
          {#if s.on && s.last}<span class="schlast t-{RUN_TONE[s.last.state]}">{runWords(s.last)}</span>{/if}
        </span>
      </button>
      <button class="schsw k" role="switch" aria-checked={s.on} aria-label={WS.switchOn(s.name)} onclick={() => pause(app, s.id, s.on)}><span class="bx"></span></button>
    </div>
  {:else}
    <div class="schempty">
      <Icon name="calendar-clock" size={22} />
      <b>{WS.empty[0]}</b>
      <span>{WS.empty[1]}</span>
      <button class="btn pri k" onclick={() => (sc.edit = {})}><Icon name="plus" size={15} />{WS.newSchedule}</button>
    </div>
  {/each}
</div>

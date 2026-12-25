<script lang="ts">
  // Making or changing a schedule: its name, what it runs (New thread's pieces for project, agent, model, effort,
  // access and where it works), the prompt (with "@" files and "/" saved prompts, as the composer has them), and when,
  // shown back in words with its next three times as the engine works them out. On a computer it sits in a dialog,
  // on a phone and a Fold on a page; `onDone` closes either.
  import { untrack } from 'svelte';
  import { useApp } from '../state/context';
  import type * as P from '../protocol/types';
  import { ACCESS_LEVELS } from '../protocol/types';
  import Icon from '../ui/Icon.svelte';
  import AccessChip from '../ui/AccessChip.svelte';
  import ComposerPop, { type PopItem } from '../screens/ComposerPop.svelte';
  import ModelMenu from '../screens/compose/ModelMenu.svelte';
  import { modelWords } from '../model-name';
  import { effortLevels, keptEffort } from '../screens/compose/effort-key';
  import AgentPic from '../ui/AgentPic.svelte';
  import ProjectKey from './ProjectKey.svelte';
  import { WC, effortName } from '../words-compose';
  import { WSM } from './words-sched-more';
  import { W, ACCESS_WHAT, accessName } from '../words';
  import { WW } from '../words-work';
  import { WS, dayTime, whenWords } from '../words-schedules';
  import { findFiles, loadPrompts } from '../state/work.svelte';
  import { save } from './act';

  let { id, onDone }: { id?: string; onDone: () => void } = $props();
  const app = useApp();
  // svelte-ignore state_referenced_locally
  const was = id ? app.schedules.get(id) : undefined;
  const pad = (n: number) => String(n).padStart(2, '0');
  const local = (t: number) => {
    const d = new Date(t);
    return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
  };
  const first = app.agents.find((a) => a.installed && !a.problem && a.id === app.settings?.defaultAgent) ?? app.agents.find((a) => a.installed && !a.problem);
  const inHour = (() => {
    const d = new Date(Date.now() + 3_600_000);
    d.setMinutes(0, 0, 0);
    return d.getTime();
  })();

  let name = $state(was?.name ?? '');
  let projectId = $state<string | undefined>(was ? was.projectId : app.projects[0]?.id);
  let agentId = $state(was?.agentId ?? first?.id ?? '');
  let model = $state<string | undefined>(was ? was.model : first ? app.startsWith(first.id).model : undefined);
  let effort = $state<string | undefined>(was ? was.effort : first ? app.startsWith(first.id).effort : undefined);
  let access = $state<P.Access>(was?.access ?? app.settings?.defaultAccess ?? 'acceptEdits');
  let worktree = $state(was?.worktree ?? false);
  let text = $state(was?.text ?? '');
  let kind = $state<P.ScheduleWhen['kind']>(was?.when.kind ?? 'daily');
  let time = $state(was?.when.kind === 'daily' ? was.when.time : '09:00');
  let days = $state<number[]>(was?.when.kind === 'daily' ? (was.when.days ?? []) : [1, 2, 3, 4, 5]);
  let every = $state(was?.when.kind === 'hours' ? was.when.every : 6);
  let from = $state(local(was?.when.kind === 'hours' ? was.when.from : inHour));
  let onceAt = $state(local(was?.when.kind === 'once' ? was.when.at : inHour));
  let line = $state(was?.when.kind === 'cron' ? was.when.line : '0 9 * * 1-5');
  let thread = $state<'new' | 'keep'>(was?.thread ?? 'new');
  let overlap = $state<'skip' | 'queue'>(was?.overlap ?? 'skip');
  let catchUp = $state(was?.catchUp ?? 60);
  let dayMost = $state(was?.dayMost ?? 24);
  let more = $state(!!was && (was.thread !== 'new' || was.overlap !== 'skip' || was.catchUp !== 60 || was.dayMost !== 24));
  let busy = $state(false);
  let error = $state<string | null>(null);

  const agent = $derived(app.agent(agentId));
  const modelName = $derived(agent ? app.modelName(agent.id, model) : undefined);
  const effortWord = $derived(effort && effortLevels(agent, model).includes(effort) ? effortName(effort) : undefined);
  const project = $derived(app.project(projectId));
  const asks = $derived(agent?.access?.[access] === 'asks');
  const when = $derived.by((): P.ScheduleWhen | null => {
    if (kind === 'daily') return { kind, time, ...(days.length && days.length < 7 ? { days: [...days].sort() } : {}) };
    if (kind === 'hours') {
      const t = new Date(from).getTime();
      return Number.isFinite(t) ? { kind, every: Math.round(Number(every)) || 0, from: t } : null;
    }
    if (kind === 'once') {
      const t = new Date(onceAt).getTime();
      return Number.isFinite(t) ? { kind, at: t } : null;
    }
    return { kind, line };
  });

  // The next times, from the engine (it knows the computer's clock changes); asked a moment after the last change.
  let next = $state.raw<number[]>([]);
  let whenError = $state<string | null>(null);
  let asked = 0;
  $effect(() => {
    const w = when;
    const n = ++asked;
    if (!w) {
      next = [];
      whenError = WS.badWhen;
      return;
    }
    const t = setTimeout(async () => {
      try {
        const r = await app.engine.call('schedule.next', { when: w, count: 3 });
        if (n !== asked) return;
        next = r.next;
        whenError = null;
      } catch (e) {
        if (n !== asked) return;
        next = [];
        whenError = e instanceof Error ? e.message : String(e);
      }
    }, 150);
    return () => clearTimeout(t);
  });

  const ready = $derived(!!name.trim() && !!text.trim() && !!agent && !!when && !whenError && !busy);
  function pickAgent(a: P.Agent) {
    if (!a.installed || a.problem) return;
    agentId = a.id;
    const d = app.startsWith(a.id);
    model = d.model;
    effort = d.effort;
  }
  function pickModel(m: string) {
    const k = keptEffort(effort, effortLevels(agent, model), effortLevels(agent, m));
    model = m;
    if (k !== undefined) effort = k || undefined;
  }
  function pickProject(pid: string | undefined) {
    projectId = pid;
    if (!app.project(pid)?.isGit) worktree = false;
  }
  function toggleDay(d: number) {
    const all = days.length ? days : [0, 1, 2, 3, 4, 5, 6];
    days = all.includes(d) ? all.filter((x) => x !== d) : [...all, d];
    if (!days.length) days = [d];
  }
  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!ready || !when) return;
    busy = true;
    error = await save(app, id, {
      name: name.trim(),
      ...(projectId ? { projectId } : {}),
      agentId,
      ...(model ? { model } : {}),
      ...(effort ? { effort } : {}),
      access,
      worktree,
      text,
      when,
      thread,
      overlap,
      catchUp: Number(catchUp),
      dayMost: Math.round(Number(dayMost)) || 1,
    });
    busy = false;
    if (!error) onDone();
  }

  // ---------- "@" files and "/" saved prompts in the prompt ----------
  let ta: HTMLTextAreaElement | undefined = $state();
  type Pop = { kind: '@' | '/'; from: number; query: string };
  let pop = $state.raw<Pop | null>(null);
  let popItems = $state.raw<PopItem[]>([]);
  let popAt = $state(0);
  let findN = 0;
  $effect(() => {
    if (app.has('prompts')) untrack(() => void loadPrompts(app));
  });
  function readPop() {
    if (!ta) return;
    const c = ta.selectionStart ?? text.length;
    const before = text.slice(0, c);
    const at = /(^|\s)@([^\s@]*)$/.exec(before);
    const sl = /(^|\n)\/(\S*)$/.exec(before);
    if (at && app.has('mentions')) {
      pop = { kind: '@', from: c - at[2].length - 1, query: at[2] };
      const n = ++findN;
      const q = at[2];
      void findFiles(app, projectId ? { projectId } : {}, q).then((paths) => {
        if (n !== findN || pop?.kind !== '@') return;
        popItems = paths.map((p) => ({ key: p, label: p, kind: 'file' }));
        popAt = 0;
      });
    } else if (sl && app.has('prompts')) {
      const q = sl[2].toLowerCase();
      pop = { kind: '/', from: c - sl[2].length - 1, query: sl[2] };
      popItems = (app.prompts ?? []).filter((p) => p.name.toLowerCase().includes(q) || p.text.toLowerCase().includes(q)).map((p) => ({ key: 'p:' + p.id, label: p.name, detail: p.text, kind: 'prompt' }));
      popAt = 0;
    } else pop = null;
  }
  function choose(it: PopItem) {
    const p = pop;
    if (!p || !ta) return;
    const c = ta.selectionStart ?? text.length;
    const put = it.kind === 'file' ? '@' + it.key + ' ' : (app.prompts?.find((x) => 'p:' + x.id === it.key)?.text ?? '');
    text = text.slice(0, p.from) + put + text.slice(c);
    pop = null;
    const at = p.from + put.length;
    queueMicrotask(() => {
      ta?.focus();
      ta?.setSelectionRange(at, at);
    });
  }
  function key(e: KeyboardEvent) {
    if (!pop || !popItems.length) return;
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      popAt = (popAt + (e.key === 'ArrowDown' ? 1 : popItems.length - 1)) % popItems.length;
    } else if (e.key === 'Enter' || e.key === 'Tab') {
      e.preventDefault();
      choose(popItems[popAt]);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      pop = null;
    }
  }
</script>

<form class="sched-ed" onsubmit={submit} novalidate>
  <label class="lab" for="sch-name">{WS.name}</label>
  <input id="sch-name" class="field" bind:value={name} placeholder={WS.namePh} maxlength="80" autocomplete="off" />

  <label class="lab" for="sch-text">{WS.prompt}</label>
  <div class="schprompt">
    {#if pop}<ComposerPop items={popItems} at={popAt} kind={pop.kind} onPick={choose} onHover={(i) => (popAt = i)} />{/if}
    <textarea id="sch-text" class="field area" rows="3" bind:this={ta} bind:value={text} placeholder={WS.promptPh} oninput={readPop} onkeydown={key} onblur={() => setTimeout(() => (pop = null), 120)}></textarea>
  </div>
  <p class="hint">{WS.promptHint}</p>

  <!-- r11-more (new-schedule-models.png, "that model selector is terrible"): the project as one key with its menu,
       and agent, model and effort as the composer's one key (ModelMenu), not rows of chips. -->
  <div class="schselrow">
    <div class="schsel">
      <h4 class="hd" id="sch-project">{W.project}</h4>
      <ProjectKey {projectId} onPick={pickProject} />
    </div>
    <div class="schsel">
      <h4 class="hd" id="sch-agent">{WSM.agentModel}</h4>
      {#if agent}
        <!-- On a computer the menu opens beside the key, so it has the window's height for the models (below the key the
             dialog leaves about 300 px and the models were cut at its edge); on a touch screen, under it. -->
        <!-- Round 15 (lane keys): effort as its own key beside it, as in the message box (EffortMenu). -->
        <span class="schkeys">
        <!-- Round 17 (lane compose): the agent, its model and the model's effort in one key and one menu. -->
        <ModelMenu agents agentId={agent.id} {model} {effort} side={app.layout === 'computer' ? 'right' : 'bottom'} align="start" label={WC.agentKey([agent.name, modelWords(modelName, effortWord)].filter(Boolean).join(' · '))} cls="ntk schag k" onAgent={(a) => { const x = app.agent(a); if (x) pickAgent(x); }} onModel={pickModel} onEffort={(ef) => (effort = ef)}>
          {#snippet button()}<AgentPic agentId={agent.id} size={15} /><span class="ell"><b class="agn">{agent.name}</b>{#if modelName}<span class="mdx">{' · ' + modelName}</span>{/if}{#if effortWord}<span class="mdx">{(modelName ? ' ' : ' · ') + effortWord}</span>{/if}</span><Icon name="chevron-down" size={13} class="chev" />{/snippet}
        </ModelMenu>
        </span>
      {:else}
        <span class="ntk still"><Icon name="bot" size={15} />{WSM.noAgent}</span>
      {/if}
    </div>
  </div>
  <h4 class="hd">{W.accessLevel}</h4>
  <div class="chips" role="radiogroup" aria-label={W.accessLevel}>
    {#each ACCESS_LEVELS as a (a)}
      <button type="button" class="chip achip k" role="radio" aria-checked={access === a} aria-label={accessName(a)} data-tip={ACCESS_WHAT[a]} onclick={() => (access = a)}><AccessChip access={a} on={access === a} /></button>
    {/each}
  </div>
  {#if asks}<p class="schasks" role="note"><Icon name="shield-alert" size={15} />{WS.asks}</p>{/if}
  {#if app.has('worktrees') && project?.isGit}
    <h4 class="hd">{WW.where}</h4>
    <div class="chips" role="radiogroup" aria-label={WW.where}>
      <button type="button" class="chip k" class:on={!worktree} role="radio" aria-checked={!worktree} onclick={() => (worktree = false)}><Icon name="folder" size={13} />{WW.folder}</button>
      <button type="button" class="chip k" class:on={worktree} role="radio" aria-checked={worktree} data-tip={WS.worktreeEach} onclick={() => (worktree = true)}><Icon name="git-branch" size={13} />{WS.worktreeWord}</button>
    </div>
  {/if}

  <h4 class="hd">{WS.when}</h4>
  <div class="tabs schkinds" role="radiogroup" aria-label={WS.when}>
    {#each ['daily', 'hours', 'once', 'cron'] as const as k (k)}
      <button type="button" class="k" class:on={kind === k} role="radio" aria-checked={kind === k} onclick={() => (kind = k)}>{WS.kinds[k]}</button>
    {/each}
  </div>
  {#if kind === 'daily'}
    <div class="schrow">
      <label class="lab" for="sch-time">{WS.at}</label>
      <input id="sch-time" class="field schtime" type="time" bind:value={time} />
    </div>
    <div class="schdays" role="group" aria-label={WS.days}>
      {#each [1, 2, 3, 4, 5, 6, 0] as d (d)}
        {@const on = !days.length || days.includes(d)}
        <button type="button" class="chip k" class:on aria-pressed={on} onclick={() => toggleDay(d)}>{WS.dayShort[d]}</button>
      {/each}
      <button type="button" class="chip k" onclick={() => (days = [1, 2, 3, 4, 5])}>{WS.weekdays}</button>
      <button type="button" class="chip k" onclick={() => (days = [])}>{WS.everyDay}</button>
    </div>
  {:else if kind === 'hours'}
    <div class="schrow">
      <label class="lab" for="sch-every">{WS.everyHours}</label>
      <input id="sch-every" class="field schnum" type="number" min="1" max="168" bind:value={every} />
      <span class="schunit">{Number(every) === 1 ? 'hour' : 'hours'}</span>
    </div>
    <div class="schrow">
      <label class="lab" for="sch-from">{WS.startingAt}</label>
      <input id="sch-from" class="field" type="datetime-local" bind:value={from} />
    </div>
  {:else if kind === 'once'}
    <div class="schrow">
      <label class="lab" for="sch-once">{WS.onceAt}</label>
      <input id="sch-once" class="field" type="datetime-local" bind:value={onceAt} />
    </div>
  {:else}
    <input id="sch-cron" class="field mono" bind:value={line} placeholder={WS.cronPh} aria-label={WS.cronLine} autocomplete="off" spellcheck="false" />
    <p class="hint">{WS.cronLine}</p>
  {/if}
  <div class="schnext" aria-live="polite">
    {#if whenError}
      <p class="bad" role="alert">{whenError}</p>
    {:else if when}
      <p><b>{WS.willRun(whenWords(when))}</b></p>
      <p>{app.machine(project?.machineId)?.name || app.machineName || 'This computer'} · {accessName(access)}</p>
      {#if next.length}
        <p>Next run · {dayTime(next[0])} ({Intl.DateTimeFormat().resolvedOptions().timeZone})</p>
        {#if next.length > 1}
          <details><summary class="k">{WS.nextTimes}</summary>
            {#each next.slice(1) as at}<p>{dayTime(at)}</p>{/each}
          </details>
        {/if}
      {/if}
    {/if}
  </div>

  <button type="button" class="schmore k inset-toggle" aria-expanded={more} onclick={() => (more = !more)}><Icon name={more ? 'chevron-down' : 'chevron-right'} size={14} />{WS.advanced}</button>
  {#if more}
    <h4 class="hd">{WS.thread}</h4>
    <div class="opts1 schopts" role="radiogroup" aria-label={WS.thread}>
      <button type="button" class="opt k" class:on={thread === 'new'} role="radio" aria-checked={thread === 'new'} onclick={() => (thread = 'new')}><span class="r"></span><span><b>{WS.threadNew}</b>{WS.threadNewHint}</span></button>
      <button type="button" class="opt k" class:on={thread === 'keep'} role="radio" aria-checked={thread === 'keep'} onclick={() => (thread = 'keep')}><span class="r"></span><span><b>{WS.threadKeep}</b>{WS.threadKeepHint}</span></button>
    </div>
    <h4 class="hd">{WS.overlap}</h4>
    <div class="chips" role="radiogroup" aria-label={WS.overlap}>
      <button type="button" class="chip k" class:on={overlap === 'skip'} role="radio" aria-checked={overlap === 'skip'} onclick={() => (overlap = 'skip')}>{WS.overlapSkip}</button>
      <button type="button" class="chip k" class:on={overlap === 'queue'} role="radio" aria-checked={overlap === 'queue'} onclick={() => (overlap = 'queue')}>{WS.overlapQueue}</button>
    </div>
    <h4 class="hd">{WS.catchUp}</h4>
    <div class="chips" role="radiogroup" aria-label={WS.catchUp}>
      {#each WS.catchUpOpts as [m, label] (m)}
        <button type="button" class="chip k" class:on={Number(catchUp) === m} role="radio" aria-checked={Number(catchUp) === m} onclick={() => (catchUp = m)}>{label}</button>
      {/each}
    </div>
    <p class="hint">{WS.catchUpHint}</p>
    <div class="schrow">
      <label class="lab" for="sch-most">{WS.dayMost}</label>
      <input id="sch-most" class="field schnum" type="number" min="1" max="96" bind:value={dayMost} />
      <span class="schunit">{WS.perDay}</span>
    </div>
    <p class="hint">{WS.clockNote}</p>
  {/if}

  {#if error}<p class="bad schsaid" role="alert">{error}</p>{/if}
  <div class="row schfoot">
    <button type="button" class="btn out k" onclick={onDone}>{W.cancel}</button>
    <button type="submit" class="btn pri k" aria-disabled={!ready} aria-busy={busy}>{id ? WS.save : WS.create}</button>
  </div>
</form>

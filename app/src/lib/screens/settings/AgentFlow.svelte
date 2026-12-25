<script lang="ts">
  // Installing, updating, signing in an agent, or choosing its program (AGENTSETUP.md; AGENTS-02, 04, 36,
  // CONNECT-52), in a dialog on a computer and a sheet on a phone (R9Sheet). First what Lumen will run, as the person
  // would type it; then each step with what it prints, and Stop; a sign-in's page to open, its code to type, and a box
  // for the code the page gives back; then what happened in words: honest when it fails, with what it left.
  import './icons-setup';
  import AgentSetupArt from './AgentSetupArt.svelte';
  // setup.css comes with Settings' parts (Parts.svelte).
  import { untrack } from 'svelte';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import R9Sheet from './R9Sheet.svelte';
  import type { AgentJob, AgentPlan } from '../../protocol/types';
  import { agentFix, agentJobs, onAgentJob, type FixKind } from '../../state/agent-jobs.svelte';
  import { makeOn } from '../../agents-there/on';
  import { updateError } from '../../state/updates.svelte';
  import { there } from '../../agents-there/store.svelte';
  import { openLink } from '../../state/link';
  import { WA } from './words-setup';
  import { WM } from './words-missing';
  import { WR26S } from '../../words-r26-settings';
  import './setup-r26.css';

  let { agentId, kind: first, machineId }: { agentId: string; kind: FixKind; machineId?: string } = $props();
  const app = useApp();
  // R22: on another computer of the set, every call goes there by its machine id (SET.md, "One door").
  const on = $derived(makeOn(app, machineId, app.machines.find((m) => m.id === machineId)?.name ?? '', () => (machineId ? (there(app).by[machineId]?.agents ?? []) : app.agents)));
  const touch = $derived(app.layout !== 'computer');
  const agent = $derived(on.agents().find((a) => a.id === agentId));
  const name = $derived(agent?.name ?? agentId);
  let plan = $state<AgentPlan | null>(null);
  let failed = $state('');
  let way = $state('');
  // r16-devin: the install's way, where the plan gives more than one (Devin's own installer, or Homebrew on a Mac).
  let iway = $state('');
  let jobId = $state<string | null>(null);
  let code = $state('');
  let path = $state('');
  let busy = $state(false);
  // What the person asked for: the row's key, then Sign in after an install.
  let asked = $state<FixKind>(untrack(() => first));
  // A job already running for this agent shows at once; one this sheet starts, from its reply.
  const job = $derived.by((): AgentJob | undefined => {
    const j = agentJobs.get(on.key(agentId));
    if (!j) return undefined;
    if (jobId ? j.id === jobId : j.state === 'working' || (asked === 'update' && j.kind === 'update' && j.state === 'failed')) return j;
    return undefined;
  });
  // A running job this sheet came upon is kept once it ends, so its outcome stays to read.
  $effect(() => {
    if (!jobId && job) jobId = job.id;
  });
  const kind = $derived<FixKind>(job ? job.kind : asked);
  const title = $derived(kind === 'install' ? WA.titleInstall(name) : kind === 'update' ? WA.titleUpdate(name) : kind === 'signIn' ? WA.titleSignIn(name) : WA.titlePath(name));
  const machine = $derived(plan?.machine ?? app.machines.find((m) => m.self)?.name ?? '');

  $effect(() => {
    const id = agentId;
    untrack(() => void load(id));
  });
  async function load(id: string) {
    try {
      plan = await on.call('agent.plan', { agentId: id });
      way = plan.signIn?.[0]?.id ?? '';
      if (!plan.installWays?.some((x) => x.id === iway)) iway = plan.installWays?.[0]?.id ?? '';
      path = plan.chosen ?? '';
    } catch (e) {
      failed = said(e);
    }
  }
  function close() {
    agentFix.open = null;
  }
  async function start(k: FixKind = kind) {
    if (busy) return;
    busy = true;
    try {
      const r =
        k === 'install'
          ? await on.call('agent.install', { agentId, ...(iway && plan?.installWays?.length ? { way: iway } : {}) })
          : k === 'update'
            ? await on.call('agent.update', { agentId })
            : await on.call('agent.signIn', { agentId, ...(way ? { way } : {}) });
      onAgentJob(on.machineId && !r.job.machineId ? { ...r.job, machineId: on.machineId } : r.job);
      jobId = r.job.id;
      code = '';
    } catch (e) {
      if (k === 'update') app.warn(updateError(e));
      else app.fail(e);
    } finally {
      busy = false;
    }
  }
  /** After a job ended: start again from the plan. */
  function again(k: FixKind = kind) {
    jobId = null;
    if (k === 'install' || k === 'update' || k === 'signIn') {
      asked = k;
      void load(agentId).then(() => start(k));
    }
  }
  async function stop() {
    if (!job) return;
    try {
      await on.call('agent.stop', { id: job.id });
    } catch (e) {
      app.fail(e);
    }
  }
  async function sendCode(e: SubmitEvent) {
    e.preventDefault();
    const text = code.trim();
    if (!job || !text) return;
    try {
      await on.call('agent.input', { id: job.id, text });
      code = '';
    } catch (err) {
      app.fail(err);
    }
  }
  async function savePath(e: SubmitEvent | null, forget = false) {
    e?.preventDefault();
    if (busy) return;
    busy = true;
    try {
      plan = await on.call('agent.path', { agentId, path: forget ? null : path.trim() });
      app.say(forget ? WA.pathForgot(name) : WA.pathSaved(name));
      close();
    } catch (err) {
      failed = said(err);
    } finally {
      busy = false;
    }
  }
  /** An engine's words, as a sentence. */
  const said = (e: unknown) => {
    const m = (e as Error)?.message || String(e);
    return m.charAt(0).toUpperCase() + m.slice(1) + (/[.!?]$/.test(m) ? '' : '.');
  };
  const output = (j: AgentJob) => j.steps.flatMap((s) => [`$ ${s.command ?? s.title}`, ...(s.output ?? [])]).join('\n');
  const icon = (s: AgentJob['steps'][number]['state']) => (s === 'done' ? 'circle-check' : s === 'failed' ? 'circle-x' : s === 'working' ? 'loader-circle' : 'circle-dashed');
  // Keeps a working step's output at its end as lines come, unless the person scrolled up to read.
  function stick(node: HTMLElement) {
    let pinned = true;
    const onScroll = () => (pinned = node.scrollTop + node.clientHeight >= node.scrollHeight - 8);
    node.addEventListener('scroll', onScroll, { passive: true });
    const mo = new MutationObserver(() => pinned && (node.scrollTop = node.scrollHeight));
    mo.observe(node, { childList: true, subtree: true, characterData: true });
    node.scrollTop = node.scrollHeight;
    return { destroy: () => (mo.disconnect(), node.removeEventListener('scroll', onScroll)) };
  }
  // Round 26 (Sam's 18): Check again, for an agent that signs in its own way: asks the computer to look again, then
  // says whether it is signed in now.
  let rechecking = $state(false);
  let rechecked = $state<'in' | 'out' | null>(null);
  async function recheck() {
    if (rechecking) return;
    rechecking = true;
    try {
      await on.call('agents.refresh', {});
      await new Promise((r) => setTimeout(r, 400));
      rechecked = agent && agent.problem !== 'not-signed-in' ? 'in' : 'out';
    } catch (e) {
      app.fail(e);
    } finally {
      rechecking = false;
    }
  }
  const needsSignIn = $derived(job?.state === 'done' && job.kind !== 'signIn' && agent?.problem === 'not-signed-in' && !!plan?.signIn?.length);
  const when = (t: number) => new Date(t).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' });
</script>

<R9Sheet {title} onClose={close} wide cls="agflow">
  {#if job}
    {@const n = job.steps.length}
    {@const at = job.steps.findIndex((s) => s.state === 'working')}
    {#if job.kind === 'signIn' && job.state === 'working'}
      <div class="afsign" aria-live="polite">
        {#if job.link}
          <p class="afl">{app.client ? WA.openPage : WA.openedHere}</p>
          <div class="aflink">
            <span class="mono afurl" title={job.link}>{job.link}</span>
            <button class="ib sm k" aria-label={WA.copyLink} data-tip={WA.copyLink} onclick={() => (app.copy(job.link!), app.say(WA.linkCopied))}><Icon name="copy" size={14} /></button>
            <button class="btn pri k sm" onclick={() => openLink(job.link!)}><Icon name="external-link" size={14} />{WA.open}</button>
          </div>
        {:else}
          <p class="afl wait"><Icon name="loader-circle" size={14} />{WA.starting(name)}</p>
        {/if}
        {#if job.code}
          <p class="afl">{WA.typeCode}</p>
          <div class="afcode">
            <span class="mono">{job.code}</span>
            <button class="ib sm k" aria-label={WA.copyCode} data-tip={WA.copyCode} onclick={() => (app.copy(job.code!), app.say(WA.codeCopied))}><Icon name="copy" size={14} /></button>
          </div>
        {/if}
        {#if job.asks}
          <form class="afpaste" onsubmit={sendCode}>
            <label class="afl" for="af-code">{WA.pasteCode}</label>
            <div class="afrow">
              <!-- svelte-ignore a11y_autofocus -->
              <input id="af-code" class="field mono" autocomplete="off" autocapitalize="off" spellcheck="false" autofocus={!touch} bind:value={code} />
              <button class="btn pri k" type="submit" aria-disabled={!code.trim()}>{WA.send}</button>
            </div>
            <small>{WA.pasteHelp(name)}</small>
          </form>
        {:else if job.link}
          <p class="afl quiet"><Icon name="loader-circle" size={14} />{WA.waiting}</p>
        {/if}
      </div>
    {:else if job.state === 'working'}
      <p class="afl wait" aria-live="polite"><Icon name="loader-circle" size={14} />{WA.working[job.kind](name)}<span class="sp"></span>{#if at >= 0}<small class="num">{WA.step(at + 1, n)}</small>{/if}</p>
    {:else}
      <p class="afend {job.state}" role="status">
        <Icon name={job.state === 'done' ? 'circle-check' : job.state === 'failed' ? 'circle-x' : 's9a-alert'} size={16} />
        <span>{job.words ?? ''}{#if needsSignIn}{' '}{WA.thenSignIn}{/if}</span>
      </p>
      {#if job.left?.length}
        <div class="afleft"><span>{WA.left}</span>{#each job.left as l (l)}<code class="mono">{l}</code>{/each}</div>
      {/if}
    {/if}

    <ol class="afsteps">
      {#each job.steps as s (s.id)}
        <li class={s.state}>
          <span class="afi"><Icon name={icon(s.state)} size={15} /></span>
          <span class="aft">
            <b>{s.title}</b>
            {#if s.command}<code class="mono wrap">{s.command}</code>{/if}
            {#if s.output?.length && s.id === 'look'}
              <span class="aflook">{s.output.join(' ')}</span>
            {:else if s.output?.length}
              <!-- svelte-ignore a11y_no_noninteractive_tabindex (a box that scrolls is reached by the keyboard to scroll it) -->
              <pre class="afout mono" use:stick tabindex="0" aria-label={WA.output}>{#if s.state === 'failed' && s.output.length > 1}{s.output.slice(0, -1).join('\n')}{'\n'}<span class="afbad">{s.output[s.output.length - 1]}</span>{:else if s.state === 'failed'}<span class="afbad">{s.output[0]}</span>{:else}{s.output.join('\n')}{/if}</pre>
            {/if}
          </span>
        </li>
      {/each}
    </ol>

    <div class="row afkeys">
      {#if job.state === 'working'}
        <span class="sp"></span>
        <button class="btn out k" onclick={stop}><Icon name="square" size={13} />{WA.stop}</button>
      {:else}
        {#if job.state !== 'done'}<button class="lk k afcopy" onclick={() => (app.copy(output(job)), app.say(WA.outputCopied))}>{WA.copyOutput}</button>{/if}
        <span class="sp"></span>
        {#if job.state === 'done'}
          {#if needsSignIn}
            <button class="btn out k" onclick={close}>{WA.done}</button>
            <button class="btn pri k" onclick={() => again('signIn')}><Icon name="s9a-log-in" size={15} />{WA.signInKey}</button>
          {:else}
            <button class="btn pri k" onclick={close}>{WA.done}</button>
          {/if}
        {:else}
          <button class="btn out k" onclick={close}>{WA.close}</button>
          <button class="btn pri k" onclick={() => again()}>{WA.tryAgain}</button>
        {/if}
      {/if}
    </div>
  {:else if failed && !plan}
    <p class="afend failed" role="alert"><Icon name="circle-x" size={16} /><span>{failed}</span></p>
    <div class="row afkeys"><span class="sp"></span><button class="btn pri k" onclick={close}>{WA.close}</button></div>
  {:else if !plan}
    <p class="afl wait"><Icon name="loader-circle" size={14} />…</p>
  {:else if kind === 'path'}
    <form class="afpath" onsubmit={(e) => savePath(e)}>
      <label class="afl" for="af-path">{WA.pathLabel}</label>
      <!-- svelte-ignore a11y_autofocus -->
      <input id="af-path" class="field mono" autocomplete="off" autocapitalize="off" spellcheck="false" autofocus placeholder={app.os === 'windows' ? WA.pathPhWin : WA.pathPh} bind:value={path} oninput={() => (failed = '')} />
      <small>{plan.chosen ? WA.pathChosen(plan.chosen) : WA.pathHelp(plan.foundAt)}</small>
      {#if failed}<p class="afend failed" role="alert"><Icon name="circle-x" size={16} /><span>{failed}</span></p>{/if}
      <div class="row afkeys">
        {#if plan.chosen}<button class="lk k" type="button" onclick={() => savePath(null, true)}>{WA.pathForget}</button>{/if}
        <span class="sp"></span>
        <button class="btn out k" type="button" onclick={close}>{WA.cancel}</button>
        <button class="btn pri k" type="submit" aria-disabled={!path.trim() || busy}>{WA.pathSave}</button>
      </div>
    </form>
  {:else}
    {@const w = kind === 'install' ? (plan.installWays?.find((x) => x.id === iway) ?? plan.install) : kind === 'update' ? plan.update : plan.signIn?.find((x) => x.id === way)}
    {@const note = kind === 'install' ? plan.installNote : kind === 'signIn' ? plan.signInNote : undefined}
    {#if kind === 'signIn' && agent?.signedOutAt}
      <p class="afend warn"><Icon name="s9a-alert" size={16} /><span>{WA.stopped(name, when(agent.signedOutAt))}</span></p>
    {/if}
    {#if w}
      {#if kind === 'signIn'}
        <div class="af-intro">
          <AgentSetupArt mode="signin"/>
          <div><strong>{machine ? 'Connect on ' + machine : 'Connect your account'}</strong>
            <p>{WA.willSignIn(name)}</p>
          </div>
        </div>
      {:else}
        <p class="afl">{kind === 'install' ? WA.willInstall(name, machine) : WA.willUpdate(name, machine, agent?.version)}</p>
      {/if}
      {#if kind === 'signIn' && (plan.signIn?.length ?? 0) > 1}
        <div class="afways" role="radiogroup" aria-label={WA.howSignIn}>
          {#each plan.signIn ?? [] as x (x.id)}
            <button class="afway k" class:on={x.id === way} role="radio" aria-checked={x.id === way} onclick={() => (way = x.id)}>
              <span class="afr" aria-hidden="true"></span>
              <span class="aft"><b>{x.label}</b>{#if x.detail}<small>{x.detail}</small>{/if}</span>
            </button>
          {/each}
        </div>
      {:else if kind === 'install' && (plan.installWays?.length ?? 0) > 1}
        <div class="afways" role="radiogroup" aria-label={WM.howInstall}>
          {#each plan.installWays ?? [] as x (x.id)}
            <button class="afway k" class:on={x.id === iway} role="radio" aria-checked={x.id === iway} onclick={() => (iway = x.id)}>
              <span class="afr" aria-hidden="true"></span>
              <span class="aft"><b>{x.label}</b>{#if x.detail}<small>{x.detail}</small>{/if}</span>
            </button>
          {/each}
        </div>
      {:else if kind === 'signIn'}
        <div class="af-method"><Icon name="user" size={17} /><div><b>{w.label}</b>{#if w.detail}<span>{w.detail}</span>{/if}</div></div>
      {/if}
      <div class="afcmd">
        <span class="afcl"><Icon name="terminal" size={15} /> {WA.itRuns}</span>
        {#each w.commands as c (c)}
          <div class="afc"><code class="mono wrap">{c}</code><button class="ib sm k" aria-label={WA.copyCommand} data-tip={WA.copyCommand} onclick={() => app.copy(c)}><Icon name="copy" size={14} /></button></div>
        {/each}
      </div>
      {#if kind !== 'signIn'}<p class="afl quiet">{WA.willShow}</p>{/if}
      <div class="row afkeys">
        <span class="sp"></span>
        <button class="btn out k" onclick={close}>{WA.cancel}</button>
        <button class="btn pri k" aria-disabled={busy} onclick={() => start()}>
          <Icon name={kind === 'install' ? 's9a-download' : kind === 'update' ? 's9a-up' : 's9a-log-in'} size={15} />{kind === 'install' ? WA.installKey : kind === 'update' ? WA.updateKey : WA.signInKey}
        </button>
      </div>
    {:else if kind === 'signIn'}
      <!-- Round 26 (Sam's 18): an agent Lumen can't sign in itself says what to do, in its own words, with the command
           to run where it has one, and Check again as its main key; no empty box. -->
      {#if rechecked === 'in'}
        <p class="afend done" role="status"><Icon name="circle-check" size={16} /><span>{WR26S.nowIn(name)}</span></p>
      {:else}
        <p class="afl afsay">{note || WR26S.signInSteps(name, machine)}</p>
        {#if agent?.signIn}
          <div class="afcmd">
            <span class="afcl">{WR26S.runThis}</span>
            <div class="afc"><code class="mono wrap">{agent.signIn}</code><button class="ib sm k" aria-label={WA.copyCommand} data-tip={WA.copyCommand} onclick={() => app.copy(agent!.signIn!)}><Icon name="copy" size={14} /></button></div>
          </div>
        {/if}
        {#if rechecked === 'out'}<p class="afend warn" role="status"><Icon name="s9a-alert" size={16} /><span>{WR26S.stillOut(name)}</span></p>{/if}
      {/if}
      <div class="row afkeys">
        <span class="sp"></span>
        {#if rechecked === 'in'}
          <button class="btn pri k" onclick={close}>{WA.done}</button>
        {:else}
          <button class="btn out k" onclick={close}>{WA.close}</button>
          {#if plan.site}<button class="btn out k" onclick={() => openLink(plan!.site)}><Icon name="external-link" size={14} />{WA.website}</button>{/if}
          <button class="btn pri k" aria-busy={rechecking} onclick={recheck}><Icon name="refresh-cw" size={14} />{rechecking ? WR26S.checking : WR26S.checkAgain}</button>
        {/if}
      </div>
    {:else}
      <p class="afl afsay">{note || WA.cantInstall(name)}</p>
      <div class="row afkeys">
        <span class="sp"></span>
        <button class="btn out k" onclick={close}>{WA.close}</button>
        <button class="btn pri k" onclick={() => openLink(plan!.site)}><Icon name="external-link" size={14} />{WA.website}</button>
      </div>
    {/if}
  {/if}
</R9Sheet>

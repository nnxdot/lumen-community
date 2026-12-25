<script lang="ts">
  // Add a project (SHELL-50, SHELL-51, CONNECT-40; PROJECTS.md): on which computer (when she has more than one),
  // then how: a folder that is there (the system's picker on the computer itself; that computer's folders browsed from
  // a phone or another computer), a clone of a repository, or a new empty folder. A clone and a new folder go where new
  // projects go on that computer; only its own app may name another folder. A clone shows git's own output as it
  // comes, with Stop, then what happened in words.
  // Round 22: opened from New thread's project menu (forNew), the project made is chosen for the thread being written
  // (newthread/new-project.ts) and the sheet closes back to it; a clone does so once it has finished.
  import { untrack } from 'svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import R9Sheet from '../screens/settings/R9Sheet.svelte';
  import { shell } from '../shell';
  import { EngineError, type ProjectJob, type ProjectsHome } from '../protocol/types';
  import { W } from '../words';
  import { WPJ } from './words-projects';
  import { madeForNew } from '../newthread/new-project';

  let { machineId: first, forNew = false, onClose }: { machineId?: string; forNew?: boolean; onClose: () => void } = $props();
  const app = useApp();
  const touch = $derived(app.layout !== 'computer');
  const self = $derived(app.machines.find((m) => m.self));
  const many = $derived(app.machines.length > 1);
  let target = $state(untrack(() => first ?? app.machines.find((m) => m.self)?.id ?? ''));
  const machine = $derived(app.machine(target) ?? self);
  const mname = $derived(machine?.name || app.machineName || 'this computer');
  /** This computer's own app, on its own computer: it may pick any folder. */
  const here = $derived(!app.client && (!machine || machine.self));
  const far = $derived(machine && !machine.self ? { machineId: machine.id } : {});
  type Way = 'folder' | 'clone' | 'make';
  let way = $state<Way>('clone');
  let home = $state<ProjectsHome | null>(null);
  let homeFailed = $state('');
  let source = $state('');
  let name = $state('');
  let parent = $state('');
  let path = $state('');
  let busy = $state(false);
  let error = $state('');
  let job = $state<ProjectJob | null>(null);
  let browsing = $state(false);
  // That computer's folders (SET.md's AddThere; round 26, the projects lane's own FolderPick), loaded when Browse is
  // first pressed.
  let There = $state.raw<typeof import('./FolderPick.svelte').default | null>(null);
  async function browse() {
    if (!machine?.online) return;
    There ??= (await import('./FolderPick.svelte')).default;
    browsing = true;
  }

  $effect(() => {
    const m = target;
    untrack(() => {
      home = null;
      homeFailed = '';
      parent = '';
      void app.engine.call('project.home', machine && !machine.self ? { machineId: m } : {}).then(
        (r) => target === m && (home = r),
        (e) => target === m && (homeFailed = e instanceof Error ? e.message : WPJ.cantReach(mname)),
      );
    });
  });
  // The clone's progress, as the computer sends it.
  $effect(() =>
    app.engine.listen((f) => {
      if (f.event === 'project.job' && job && f.data.job.id === job.id) job = f.data.job;
    }),
  );
  /** A project made: from New thread, chosen for the thread being written and back to it. */
  function made(projectId: string | undefined) {
    if (!forNew) return false;
    madeForNew(app, projectId);
    onClose();
    return true;
  }
  // From New thread, a finished clone goes straight back to it, chosen.
  $effect(() => {
    if (forNew && job?.state === 'done') untrack(() => (app.say(WPJ.cloned(repoName(job?.path ?? ''))), made(job?.projectId)));
  });

  const repoName = (s: string) => (s.trim().replace(/[\\/]+$/, '').split(/[\\/:]/).pop() ?? '').replace(/\.git$/, '');
  const into = $derived(parent || home?.folder || (here ? home?.suggested : '') || '');
  const sep = $derived(machine?.os === 'windows' || (!machine && app.os === 'windows') ? '\\' : '/');
  const folder = $derived((way === 'clone' ? name.trim() || repoName(source) : name.trim()) || '');
  const whole = $derived(into && folder ? `${into.replace(/[\\/]+$/, '')}${sep}${folder}` : '');
  const homeMissing = $derived(!!home && !home.folder && !parent && !here);
  const why = $derived(
    homeMissing ? WPJ.intoNone(mname) : machine && !machine.online ? WPJ.cantReach(mname) : way === 'clone' && !source.trim() ? WPJ.needSource : !folder ? WPJ.needName : '',
  );

  async function chooseInto() {
    const f = await shell.pickFolder(WPJ.homePick).catch(() => null);
    if (f) parent = f;
  }
  async function ensureHome() {
    // The computer's own app, with where new projects go not chosen yet: the folder shown is chosen by pressing on.
    if (here && home && !home.folder && !parent && home.suggested) home = await app.engine.call('project.homeSet', { folder: home.suggested });
  }
  async function go(e?: Event) {
    e?.preventDefault();
    if (busy || why) return;
    busy = true;
    error = '';
    try {
      await ensureHome();
      const at = parent && here ? { parent } : {};
      const nm = name.trim() ? { name: name.trim() } : {};
      if (way === 'clone') {
        const r = await app.engine.call('project.clone', { source: source.trim(), ...nm, ...at, ...far });
        job = r.job;
      } else {
        const r = await app.engine.call('project.make', { name: name.trim(), ...at, ...far });
        app.say(WPJ.madeFolder(r.project.name));
        if (!made(r.project.id)) onClose();
      }
    } catch (x) {
      error = x instanceof EngineError || x instanceof Error ? x.message : String(x);
    }
    busy = false;
  }
  async function addFolder(e?: Event) {
    e?.preventDefault();
    if (shell.on) {
      const f = await shell.pickFolder(W.addProjectTitle).catch(() => null);
      const p = f ? await app.addProject(f) : null;
      if (p && !made(p.id)) onClose();
      return;
    }
    const p = path.trim() ? await app.addProject(path.trim()) : null;
    if (p && !made(p.id)) onClose();
  }
  async function stop() {
    if (job) await app.engine.call('project.jobStop', { id: job.id, ...far }).catch((x) => app.fail(x));
  }
  function again() {
    job = null;
    error = '';
  }
  function newThread() {
    const pid = job?.projectId;
    onClose();
    app.startNew();
    if (pid) app.pickProject(pid);
  }
  /** Keeps a box that grows scrolled to its end while it is there. */
  function stick(node: HTMLElement) {
    const o = new MutationObserver(() => (node.scrollTop = node.scrollHeight));
    o.observe(node, { childList: true, characterData: true, subtree: true });
    node.scrollTop = node.scrollHeight;
    return { destroy: () => o.disconnect() };
  }
  // With a choice of computers the title is plain; a phone's one computer is named.
  const title = $derived(!many && app.client ? WPJ.newOn(mname) : WPJ.newTitle);
</script>

{#if browsing && machine && There}
  <There machineId={machine.id} name={mname} onAdded={(id) => made(id)} onDone={() => { browsing = false; onClose(); }} />
{:else}
  <R9Sheet {title} onClose={onClose} wide cls="pjnew">
    {#if job}
      <div class="pjjob" data-state={job.state}>
        {#if job.state === 'working'}
          <p class="pjl wait" aria-live="polite"><Icon name="loader-circle" size={14} />{WPJ.cloning(mname)}</p>
        {:else}
          <p class="pjend {job.state}" role="status">
            <Icon name={job.state === 'done' ? 'circle-check' : job.state === 'failed' ? 'circle-x' : 'circle-alert'} size={16} />
            <span>{job.state === 'done' ? WPJ.cloned(repoName(job.path)) : (job.words ?? '')}</span>
          </p>
        {/if}
        <div class="pjsrc"><code class="mono wrap">{job.source}</code><Icon name="arrow-right" size={13} /><code class="mono wrap">{job.path}</code></div>
        <!-- svelte-ignore a11y_no_noninteractive_tabindex (a box that scrolls is reached by the keyboard to scroll it) -->
        <pre class="pjout mono" use:stick tabindex="0" aria-label={WPJ.output}>{#if job.state === 'failed' && (job.output?.length ?? 0) > 0}{(job.output ?? []).slice(0, -1).join('\n')}{(job.output?.length ?? 0) > 1 ? '\n' : ''}<span class="pjbad">{job.output?.at(-1)}</span>{:else}{(job.output ?? []).join('\n') || ' '}{/if}</pre>
        {#if job.state === 'done'}<p class="pjnote">{WPJ.noScriptsFromRepo}</p>{/if}
        <div class="row pjkeys">
          {#if job.state === 'working'}
            <span class="sp"></span>
            <button class="btn out k" onclick={stop}><Icon name="square" size={13} />{WPJ.stop}</button>
          {:else if job.state === 'done'}
            <span class="sp"></span>
            <button class="btn out k" onclick={onClose}>{WPJ.done}</button>
            <button class="btn pri k" onclick={newThread}><Icon name="plus" size={15} />{WPJ.newThread}</button>
          {:else}
            <button class="lk k" onclick={() => (app.copy((job?.output ?? []).join('\n')), app.say(WPJ.outputCopied))}>{WPJ.copyOutput}</button>
            <span class="sp"></span>
            <button class="btn out k" onclick={onClose}>{WPJ.close}</button>
            <button class="btn pri k" onclick={again}>{WPJ.tryAgain}</button>
          {/if}
        </div>
      </div>
    {:else}
      {#if many}
        <div class="pjfield">
          <span class="pjlab" id="pj-on">{WPJ.on}</span>
          <div class="pjmachines" role="radiogroup" aria-labelledby="pj-on">
            {#each app.machines as m (m.id)}
              <button type="button" class="pjm k" class:on={m.id === target} role="radio" aria-checked={m.id === target} disabled={!m.online} data-tip={m.online ? undefined : WPJ.cantReach(m.name)} onclick={() => (target = m.id)}>
                <Icon name={m.os === 'linux' ? 'server' : m.self && !app.client ? 'monitor' : 'laptop'} size={15} /><span class="ell bidi">{m.name}</span><span class="dot" class:off={!m.online} aria-hidden="true"></span>
              </button>
            {/each}
          </div>
        </div>
      {/if}
      <div class="opts pjways" role="radiogroup" aria-label={WPJ.ways}>
        {#each [['folder', WPJ.wayFolder, WPJ.wayFolderSub, 'folder-open'], ['clone', WPJ.wayClone, WPJ.wayCloneSub, 'download'], ['make', WPJ.wayMake, WPJ.wayMakeSub, 'folder-plus']] as [w, t, sub, ic] (w)}
          <button type="button" class="opt k" class:on={way === w} role="radio" aria-checked={way === w} onclick={() => ((way = w as Way), (error = ''))}>
            <span class="r" aria-hidden="true"></span>
            <span><b><Icon name={ic} size={14} />{t}</b><small>{sub}</small></span>
          </button>
        {/each}
      </div>
      <small class="pjhelp pjwaysub">{way === 'folder' ? WPJ.wayFolderSub : way === 'clone' ? WPJ.wayCloneSub : WPJ.wayMakeSub}.</small>

      {#if way === 'folder'}
        {#if here && shell.on}
          <div class="row pjkeys">
            <span class="sp"></span>
            <button class="btn out k" type="button" onclick={onClose}>{WPJ.cancel}</button>
            <button class="btn pri k" type="button" onclick={() => addFolder()}><Icon name="folder-open" size={15} />{WPJ.chooseFolder}</button>
          </div>
        {:else if here}
          <form onsubmit={addFolder}>
            <label class="pjlab" for="pj-path">{WPJ.pathLabel}</label>
            <input id="pj-path" class="field mono" autocomplete="off" autocapitalize="off" spellcheck="false" placeholder={app.os === 'windows' ? WPJ.pathPhWin : WPJ.pathPh} bind:value={path} />
            <div class="row pjkeys">
              <span class="sp"></span>
              <button class="btn out k" type="button" onclick={onClose}>{WPJ.cancel}</button>
              <button class="btn pri k" type="submit" aria-disabled={!path.trim()}>{WPJ.addIt}</button>
            </div>
          </form>
        {:else}
          <div class="row pjkeys">
            <span class="sp"></span>
            <button class="btn out k" type="button" onclick={onClose}>{WPJ.cancel}</button>
            <button class="btn pri k" type="button" aria-disabled={!machine?.online} onclick={browse}><Icon name="folder-open" size={15} />{WPJ.browseThere(mname)}</button>
          </div>
        {/if}
      {:else}
        <form onsubmit={go}>
          {#if way === 'clone'}
            <label class="pjlab" for="pj-src">{WPJ.source}</label>
            <!-- svelte-ignore a11y_autofocus -->
            <input id="pj-src" class="field mono" autocomplete="off" autocapitalize="off" spellcheck="false" inputmode="url" autofocus={!touch} placeholder={WPJ.sourcePh} bind:value={source} oninput={() => (error = '')} />
            <small class="pjhelp">{here ? WPJ.sourceHelpHere : WPJ.sourceHelp}</small>
          {/if}
          <label class="pjlab" for="pj-name">{WPJ.name}</label>
          <!-- svelte-ignore a11y_autofocus -->
          <input id="pj-name" class="field" autocomplete="off" autocapitalize="off" spellcheck="false" autofocus={!touch && way === 'make'} placeholder={way === 'clone' ? repoName(source) || WPJ.nameFrom : WPJ.namePh} bind:value={name} oninput={() => (error = '')} />
          <div class="pjinto">
            <span class="pjlab">{WPJ.into}</span>
            {#if homeFailed}
              <p class="pjwarn" role="alert"><Icon name="circle-alert" size={14} />{homeFailed}</p>
            {:else if !home}
              <p class="pjl quiet">{WPJ.loading}</p>
            {:else if homeMissing}
              <p class="pjwarn"><Icon name="circle-alert" size={14} />{WPJ.intoNone(mname)}</p>
            {:else}
              <div class="pjpath">
                <Icon name="folder" size={14} /><code class="mono ell" data-tip={into}>{into}</code>
                {#if here && shell.on}<button class="lk k" type="button" onclick={chooseInto}>{WPJ.change}</button>{/if}
              </div>
              {#if here && !home.folder && !parent}<small class="pjhelp">{WPJ.intoNoneHere}</small>{/if}
              {#if whole}<small class="pjhelp pjwill">{WPJ.willBe(whole)}</small>{/if}
            {/if}
          </div>
          {#if error}<p class="pjend failed" role="alert"><Icon name="circle-x" size={16} /><span>{error}</span></p>{/if}
          <div class="row pjkeys">
            <span class="sp"></span>
            <button class="btn out k" type="button" onclick={onClose}>{WPJ.cancel}</button>
            <button class="btn pri k" type="submit" aria-disabled={!!why || busy} aria-busy={busy} data-tip={why || undefined}><Icon name={way === 'clone' ? 'download' : 'folder-plus'} size={15} />{way === 'clone' ? WPJ.clone : WPJ.make}</button>
          </div>
        </form>
      {/if}
    {/if}
  </R9Sheet>
{/if}

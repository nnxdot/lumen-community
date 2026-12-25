<script lang="ts">
  // Round 26, item 26 (PROJECTS.md, "A thread becomes a project"): a thread with no project works in Lumen's own folder
  // for it. Here its folder becomes a project, under the name she gives, in the folder for new projects on the thread's
  // computer (the folder New project uses), and the thread is filed in it (project.fromThread). Opened from the
  // thread's menu (context/items.ts: right-click, or held on a phone).
  import { untrack } from 'svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import R9Sheet from '../screens/settings/R9Sheet.svelte';
  import type { ProjectsHome } from '../protocol/types';
  import { WR26P } from '../words-r26-projects';
  import { WPJ } from './words-projects';
  import './projects-r26.css';

  let { threadId, onClose }: { threadId: string; onClose: () => void } = $props();
  const app = useApp();
  const touch = $derived(app.layout !== 'computer');
  const shell = $derived(app.shells.get(threadId));
  const machine = $derived(app.machine(shell?.machineId));
  const mname = $derived(machine?.name || app.machineName || 'this computer');
  /** This computer's own app, for a thread of its own: where new projects go may be chosen by pressing on. */
  const here = $derived(!app.client && (!machine || machine.self));
  const sep = $derived(machine?.os === 'windows' ? '\\' : '/');
  /** A name a folder can have, from the thread's title: at most 40 characters, ended at a whole word. */
  const fromTitle = (t: string) => {
    const all = t.replace(/[\\/:*?"<>|]+/g, ' ').replace(/\s+/g, ' ').trim();
    const head = all.slice(0, 40);
    const cut = all.length <= 40 || /\s/.test(all[40]) ? head : head.replace(/\s+\S*$/, '') || head;
    return cut.replace(/[. ]+$/, '');
  };
  let name = $state(untrack(() => fromTitle(app.shells.get(threadId)?.title ?? '') || 'project'));
  let home = $state<ProjectsHome | null>(null);
  let failed = $state('');
  let busy = $state(false);
  let error = $state('');
  void app.engine.call('project.home', untrack(() => (machine && !machine.self ? { machineId: machine.id } : {}))).then(
    (r) => (home = r),
    (e) => (failed = e instanceof Error ? e.message : String(e)),
  );
  const into = $derived(home?.folder || (here ? home?.suggested : '') || '');
  const whole = $derived(into && name.trim() ? `${into.replace(/[\\/]+$/, '')}${sep}${name.trim()}` : '');
  const working = $derived(shell?.run === 'working' || shell?.run === 'waiting');
  const why = $derived(working ? WR26P.makeWorking : !name.trim() ? WPJ.needName : home && !into ? WR26P.makeNoHome(mname) : !home ? WR26P.makeLoading : '');

  async function go(e?: Event) {
    e?.preventDefault();
    if (busy || why) return;
    busy = true;
    error = '';
    try {
      if (here && home && !home.folder && home.suggested) home = await app.engine.call('project.homeSet', { folder: home.suggested });
      const r = await app.engine.call('project.fromThread', { threadId, name: name.trim() });
      app.say(WR26P.made(r.project.name));
      onClose();
    } catch (x) {
      error = x instanceof Error ? x.message : String(x);
    }
    busy = false;
  }
</script>

<R9Sheet title={WR26P.makeTitle} {onClose} cls="pjnew pjmake">
  <form onsubmit={go}>
    <label class="pjlab" for="pj-mk-name">{WR26P.makeName}</label>
    <!-- svelte-ignore a11y_autofocus -->
    <input id="pj-mk-name" class="field" autocomplete="off" autocapitalize="off" spellcheck="false" autofocus={!touch} bind:value={name} oninput={() => (error = '')} />
    <div class="pjinto">
      <span class="pjlab">{WPJ.into}</span>
      {#if failed}
        <p class="pjwarn" role="alert"><Icon name="circle-alert" size={14} />{failed}</p>
      {:else if !home}
        <p class="pjl quiet">{WR26P.makeLoading}</p>
      {:else if !into}
        <p class="pjwarn"><Icon name="circle-alert" size={14} />{WR26P.makeNoHome(mname)}</p>
      {:else}
        <div class="pjpath"><Icon name="folder" size={14} /><code class="mono ell" data-tip={whole || into}>{whole || into}</code></div>
        <small class="pjhelp">{WR26P.makeWhere(into)}</small>
      {/if}
    </div>
    <p class="pjnote">{WR26P.makeKeeps}</p>
    {#if error}<p class="pjend failed" role="alert"><Icon name="circle-x" size={16} /><span>{error}</span></p>{/if}
    <div class="row pjkeys">
      <span class="sp"></span>
      <button class="btn out k" type="button" onclick={onClose}>{WPJ.cancel}</button>
      <button class="btn pri k" type="submit" aria-disabled={!!why || busy} aria-busy={busy} data-tip={why || undefined}><Icon name="folder-plus" size={15} />{WR26P.makeKey}</button>
    </div>
  </form>
</R9Sheet>

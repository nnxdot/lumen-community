<script lang="ts" module>
  export type GitWhat = 'isolate' | 'merge' | 'discard' | 'commit' | 'push' | 'pr';
</script>

<script lang="ts">
  // The dialogs of a thread's git work, each saying what will happen to the person's files before it happens:
  // moving to a worktree, merging into the project's folder, discarding the worktree, committing (with a message the
  // agent can propose, and which files), pushing, and opening a pull request. A conflict or a hook's refusal is shown
  // in git's own words.
  import { useApp } from '../state/context';
  import Ask from './Ask.svelte';
  import Path from '../ui/Path.svelte';
  import type { Branch, ReviewFile } from '../protocol/types';
  import { branches, commit, discard, gitState, isolate, merge, openPr, proposeMessage, push, type GitResult } from '../state/work.svelte';
  import { W } from '../words';
  import { WW } from '../words-work';
  import Pick from '../ui/Pick.svelte';

  let { id, what, files = [], onDone }: { id: string; what: GitWhat; files?: ReviewFile[]; onDone: () => void } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const project = $derived(app.project(s?.projectId));
  const pname = $derived(project?.name);
  const branch = $derived(s?.worktree?.branch ?? project?.branch ?? '');
  const g = $derived(s?.projectId ? app.git.get(s.projectId) : undefined);
  let busy = $state(false);
  let error = $state<{ lead: string; text: string } | null>(null);
  let carry = $state(true);
  let message = $state('');
  let proposing = $state(false);
  // Which files go in the commit: all of them unless some are unticked.
  let off = $state<Record<string, boolean>>({});
  const chosen = $derived(files.filter((f) => !off[f.path]).map((f) => f.path));
  let title = $state('');
  let body = $state('');
  let base = $state('');
  let draft = $state(false);
  let bases = $state.raw<Branch[]>([]);

  async function propose() {
    proposing = true;
    const m = await proposeMessage(app, id);
    proposing = false;
    if (m !== null && !message.trim()) message = m;
    else if (m !== null) message = m;
  }
  $effect(() => {
    if (what === 'commit' && !message) void propose();
    if (what === 'pr') {
      title = s?.title ?? '';
      base = s?.worktree?.base ?? '';
      if (s?.projectId) {
        void gitState(app, { projectId: s.projectId });
        void branches(app, s.projectId).then((b) => (bases = b.filter((x) => x.name !== s?.worktree?.branch)));
      }
    }
  });
  function fail(r: GitResult, lead: string) {
    if (r.ok) return false;
    error = { lead, text: r.text };
    return true;
  }
  async function yes() {
    busy = true;
    error = null;
    try {
      if (what === 'isolate') {
        const r = await isolate(app, id, carry);
        if (r.ok) onDone();
      } else if (what === 'merge') {
        if (!fail(await merge(app, id), WW.mergeFailed)) onDone();
      } else if (what === 'discard') {
        const r = await discard(app, id);
        if (!fail(r, W.failedAction)) onDone();
      } else if (what === 'commit') {
        if (!message.trim()) return;
        const r = await commit(app, id, message.trim(), chosen.length === files.length ? undefined : chosen);
        if (!fail(r, WW.commitRefused)) onDone();
      } else if (what === 'push') {
        if (!fail(await push(app, id), WW.pushFailed)) onDone();
      } else if (what === 'pr') {
        if (!title.trim()) return;
        const r = await openPr(app, id, { title: title.trim(), body, ...(base ? { base } : {}), draft });
        if (!r.ok) error = { lead: r.code === 'unavailable' ? (g?.gh === 'signed-out' ? WW.ghSignedOut : WW.ghMissing) : W.failedAction, text: r.text };
        else onDone();
      }
    } finally {
      busy = false;
    }
  }
  const gh = $derived(g?.gh ?? 'ready');
</script>

{#if what === 'isolate'}
  <Ask title={WW.isolateAsk} text={WW.isolateText(project?.branch ?? 'HEAD')} yes={WW.isolateKey} {busy} {error} onYes={yes} {onDone}>
    <label class="tick"><input type="checkbox" bind:checked={carry} />{WW.carry}</label>
    {#if s?.run === 'working' || s?.run === 'waiting'}<p class="hint">{WW.isolateLater}</p>{/if}
  </Ask>
{:else if what === 'merge'}
  <Ask title={WW.mergeAsk(branch)} text={WW.mergeText(pname)} yes={WW.merge} {busy} {error} wide={!!error} onYes={yes} {onDone} />
{:else if what === 'discard'}
  <Ask title={WW.discardAsk} text={WW.discardText(branch)} yes={WW.discard} danger {busy} {error} onYes={yes} {onDone} />
{:else if what === 'push'}
  <Ask title={WW.push} text={WW.commitWhere(branch)} yes={WW.push} {busy} {error} wide={!!error} onYes={yes} {onDone} />
{:else if what === 'commit'}
  <Ask title={WW.commitTitle} text={WW.commitWhere(branch)} yes={WW.commit} wide {busy} {error} disabled={!message.trim() || !chosen.length} why={!chosen.length ? WW.commitNothing : WW.commitMsg} onYes={yes} {onDone}>
    <div class="labrow"><label class="lab" for="cm-msg">{WW.commitMsg}</label><button type="button" class="lk k" aria-busy={proposing} onclick={propose}>{proposing ? WW.commitProposing : WW.propose}</button></div>
    <textarea id="cm-msg" class="field area mono" rows="4" bind:value={message} placeholder={proposing ? WW.commitProposing : ''}></textarea>
    {#if files.length}
      <div class="lab">{WW.commitFiles(chosen.length, files.length)}</div>
      <div class="cfl">
        {#each files as f (f.path)}
          <label class="tick"><input type="checkbox" checked={!off[f.path]} onchange={(e) => (off = { ...off, [f.path]: !(e.currentTarget as HTMLInputElement).checked })} /><Path path={f.path} /></label>
        {/each}
      </div>
    {/if}
  </Ask>
{:else if what === 'pr'}
  {#if gh !== 'ready' || g?.host === 'other'}
    <Ask title={WW.openPr} yes={WW.checkAgain} onYes={() => s?.projectId && gitState(app, { projectId: s.projectId })} {onDone}>
      <p>{g?.host === 'other' ? WW.ghNotGithub : gh === 'missing' ? WW.ghMissing : WW.ghSignedOut}</p>
      {#if gh === 'signed-out'}<button type="button" class="btn out k" onclick={() => { onDone(); app.openSettings('account'); }}>{WW.ghSignInKey}</button>{/if}
    </Ask>
  {:else}
    <Ask title={WW.openPr} text={WW.prPushes} yes={WW.prKey} wide {busy} {error} disabled={!title.trim()} why={WW.prTitle} onYes={yes} {onDone}>
      <label class="lab" for="pr-title">{WW.prTitle}</label>
      <input id="pr-title" class="field bidi" bind:value={title} />
      <label class="lab" for="pr-body">{WW.prBody}</label>
      <textarea id="pr-body" class="field area bidi" rows="5" bind:value={body}></textarea>
      <label class="lab" for="pr-base">{WW.prBase}</label>
      <Pick id="pr-base" label={WW.prBase} pick="pr-base" value={base} options={[...(base && !bases.some((b) => b.name === base) ? [{ value: base, label: base }] : []), ...bases.map((b) => ({ value: b.name, label: b.name }))]} onpick={(v) => (base = v)} />
      <label class="tick"><input type="checkbox" bind:checked={draft} />{WW.prDraft}</label>
    </Ask>
  {/if}
{/if}

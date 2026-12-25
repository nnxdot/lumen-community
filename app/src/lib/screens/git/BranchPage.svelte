<script lang="ts">
  import GitSkeleton from "./GitSkeleton.svelte";
  // A branch's page (PANELS-13): where it is against its upstream or the default branch, its last commit, and its keys:
  // Switch (asked first), New branch from it, Copy the name, the thread that works on it.
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import Ask from '../Ask.svelte';
  import { age } from '../../time';
  import { dot } from '../../words';
  import { repoOf } from './repo.svelte';
  import { WG } from './words-git';
  import BranchAsk from './BranchAsk.svelte';

  let { name, phone = false }: { name: string; phone?: boolean } = $props();
  const app = useApp();
  const r = repoOf(app);
  const b = $derived(r.branches?.branches.find((x) => x.name === name));
  let ask = $state<null | 'switch' | 'new'>(null);
  let error = $state<{ lead: string; text: string } | null>(null);
  let busy = $state(false);
  async function doSwitch() {
    busy = true;
    error = null;
    try {
      await app.engine.call('git.switch', { ...r.place, branch: name });
      app.say(WG.switched(b?.remote ? name.slice(name.indexOf('/') + 1) : name));
      ask = null;
      void r.load('branches', true);
      void r.load('history', true);
    } catch (e) {
      error = { lead: WG.notDone, text: (e as Error)?.message || String(e) };
    } finally {
      busy = false;
    }
  }
  function openThread(id: string) {
    app.view = 'item';
    if (app.layout === 'phone') app.pushPage(id, 'thread');
    else app.select(id, 'thread');
  }
</script>

{#if b}
  <div class="gpage">
    <h2 class="gtitle mono">{b.name}</h2>
    <p class="gmeta">
      {#if b.current}<span class="stl grey">{WG.current}</span>{/if}
      {#if b.gone}<span class="stl amber">{WG.gone}</span>{/if}
      <span class="ell">{dot(b.against ? `${b.ahead || b.behind ? [b.ahead ? WG.ahead(b.ahead) : '', b.behind ? WG.behind(b.behind) : ''].filter(Boolean).join(', ') : WG.even} ${WG.against(b.against)}` : undefined, b.upstream && b.upstream !== b.against ? b.upstream : undefined)}</span>
    </p>
    <div class="glast"><Icon name="git-commit-horizontal" size={15} /><span class="ell bidi">{b.subject}</span><span class="tm">{age(b.at, app.minute)}</span></div>
    <div class="gkeys">
      {#if !b.current && !r.branches?.worktree}<button class="btn pri k" onclick={() => ((error = null), (ask = 'switch'))}><Icon name="git-branch" size={15} />{WG.switchTo}</button>{/if}
      {#if !b.remote}<button class="btn out k" onclick={() => (ask = 'new')}><Icon name="plus" size={15} />{WG.newBranch}</button>{/if}
      <button class="btn out k" onclick={() => (app.copy(b.name), app.say(WG.copied))}><Icon name="copy" size={15} />{WG.copyName}</button>
      {#if b.threadId}<button class="btn out k" onclick={() => openThread(b.threadId!)}><Icon name="message-square-text" size={15} />{WG.openThread}</button>{/if}
    </div>
    {#if r.branches?.worktree && !b.current}<p class="gnote">{WG.worktreeStays}</p>{/if}
  </div>
{:else}
  <GitSkeleton label={WG.loading} detail />
{/if}
{#if ask === 'switch'}
  <Ask title={WG.switchAsk(name)} text={WG.switchText(r.branches?.dirty ?? 0)} yes={WG.switchKey} {busy} {error} onYes={doSwitch} onDone={() => (ask = null)} />
{:else if ask === 'new'}
  <BranchAsk from={name} onDone={() => (ask = null)} />
{/if}

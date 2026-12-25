<script lang="ts">
  import GitSkeleton from "./GitSkeleton.svelte";
  // A commit's page (PANELS-20): its subject and message, who and when, its branches and tags, its parents, and the
  // files it changed against its first parent, each opening to its diff. Copy its id; open it on GitHub.
  import { onMount } from 'svelte';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { age } from '../../time';
  import { dot, n0 } from '../../words';
  import { openLink } from '../../state/work.svelte';
  import type { CommitPage } from '../../protocol/types-github';
  import { repoOf, type Repo } from './repo.svelte';
  import { repoOfProject } from './links';
  import { WG } from './words-git';
  import GitDiff from './GitDiff.svelte';

  // Round 16 (ghlinks): `repo`, a page's own place (a GitHub link's pane on one of this computer's projects); `onFail`
  // takes what went wrong instead of the page's own words.
  let { id, phone = false, repo, onFail }: { id: string; phone?: boolean; repo?: Repo; onFail?: (e: unknown) => void } = $props();
  const app = useApp();
  // svelte-ignore state_referenced_locally
  const r = repo ?? repoOf(app);
  let c = $state.raw<CommitPage | null>(null);
  let failed = $state<string | null>(null);
  onMount(() => {
    void app.engine.call('git.show', { ...r.place, id }).then(
      (x) => (c = x.commit),
      (e) => (onFail ? onFail(e) : (failed = (e as Error)?.message || String(e))),
    );
  });
  const gh = $derived(r.projectId ? repoOfProject(app, r.projectId) : null);
  const refName = (x: string) => x.replace(/^HEAD -> /, '').replace(/^tag: /, '');
  const add = $derived(c?.files.reduce((n, f) => n + f.add, 0) ?? 0);
  const del = $derived(c?.files.reduce((n, f) => n + f.del, 0) ?? 0);
</script>

{#if c}
  <div class="gpage">
    <h2 class="gtitle bidi">{c.subject}</h2>
    <p class="gmeta"><span class="mono">{c.short}</span><span class="ell">{dot(c.author, age(c.at, app.minute), WG.parents(c.parents.length))}</span></p>
    {#if c.refs?.length}<p class="grefs big">{#each c.refs as x (x)}<span class="gref" class:head={x.startsWith('HEAD')} class:tag={x.startsWith('tag:')}>{#if x.startsWith('tag:')}<Icon name="tag" size={11} />{/if}{refName(x)}</span>{/each}</p>{/if}
    {#if c.body}<p class="gbody bidi">{c.body}</p>{/if}
    <div class="gkeys">
      <button class="btn out k" onclick={() => (app.copy(c!.id), app.say(WG.copied))}><Icon name="copy" size={15} />{WG.copyId}</button>
      {#if gh}<button class="btn out k" onclick={() => openLink(`https://github.com/${gh}/commit/${c!.id}`)}><Icon name="external-link" size={15} />{WG.openOnGithub}</button>{/if}
    </div>
    <h4 class="hd">{WG.files(c.files.length + (c.moreFiles ?? 0))}<span class="sp"></span><span class="ad num">+{n0(add)}</span> <span class="rm num">−{n0(del)}</span></h4>
    <div class="gdiffs">
      {#each c.files as f, i (f.path)}
        <GitDiff path={f.path} from={f.from} status={f.status} add={f.add} del={f.del} binary={f.binary} open={i === 0 && c.files.length <= 3} read={() => app.engine.call('git.showFile', { ...r.place, id: c!.id, path: f.path })} />
      {/each}
      {#if c.moreFiles}<p class="gempty sm">{WG.moreFiles(c.moreFiles)}</p>{/if}
    </div>
  </div>
{:else if failed}
  <p class="gempty">{failed}</p>
{:else}
  <GitSkeleton label={WG.loading} detail />
{/if}

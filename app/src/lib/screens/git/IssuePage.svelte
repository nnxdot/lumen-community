<script lang="ts">
  import GitSkeleton from "./GitSkeleton.svelte";
  // An issue's page (PANELS-21): its title, open or closed, its labels, what it says and its comments, a comment box,
  // and Open on GitHub.
  import { onMount } from 'svelte';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import Markdown from '../../markdown/Markdown.svelte';
  import { age } from '../../time';
  import { dot } from '../../words';
  import { openLink } from '../../state/work.svelte';
  import type { IssuePage } from '../../protocol/types-github';
  import { repoOf, type Repo } from './repo.svelte';
  import { WG } from './words-git';
  import Timeline from './Timeline.svelte';
  import { setContext } from 'svelte';
  import { ghDoc } from './gh-md';
  import GhAvatar from './GhAvatar.svelte';
  import GhLabels from './GhLabels.svelte';
  import { ghGet } from './gh-cache';
  import './ghlook.css';

  // Round 16 (ghlinks): `repo`, a page's own place (a GitHub link's pane, any repository); `onRead` may turn the page
  // away (an issue that is a pull request); `onFail` takes what went wrong instead of the page's own words; `onGithub`
  // false where the page's head has Open in browser already.
  let { n, phone = false, repo, onRead, onFail, onGithub = true }: { n: number; phone?: boolean; repo?: Repo; onRead?: (x: IssuePage) => boolean; onFail?: (e: unknown) => void; onGithub?: boolean } = $props();
  const app = useApp();
  setContext('lumen-gh', true);
  // svelte-ignore state_referenced_locally
  const r = repo ?? repoOf(app);
  let x = $state.raw<IssuePage | null>(null);
  let failed = $state<string | null>(null);
  let text = $state('');
  // Round 17: what was read before shows at once (gh-cache.ts); after a comment, fresh.
  let fresh = false;
  const show = (v: { issue: IssuePage }) => {
    if (onRead?.(v.issue) !== false) x = v.issue;
  };
  const read = () =>
    ghGet(app, 'gh.issue', { ...r.place, number: n }, fresh, show).then(
      show,
      (e) => (onFail && !x ? onFail(e) : (failed = (e as Error)?.message || String(e))),
    );
  onMount(() => void read());
  async function send() {
    const body = text.trim();
    if (!body) return;
    const ok = await r.act('comment', () => app.engine.call('gh.issueComment', { ...r.place, number: n, body }), ['issues'], WG.done.comment);
    if (ok) {
      text = '';
      fresh = true;
      void read();
    }
  }
</script>

{#if x}
  <div class="gpage">
    <h2 class="gtitle bidi">{x.title} <span class="gnum">#{x.number}</span></h2>
    <p class="gmeta"><span class="stl {x.open ? 'green' : 'merged'}"><Icon name={x.open ? 'circle-dot' : 'circle-check'} size={11} />{x.open ? WG.issueOpen : WG.issueClosed}</span><GhAvatar login={x.author} size={18} /><span class="ell">{dot(WG.by(x.author), age(x.createdAt, app.minute), x.comments ? WG.comments(x.comments) : undefined)}</span></p>
    {#if x.tags?.length || x.labels?.length}<p class="grefs big"><GhLabels tags={x.tags} names={x.labels} /></p>{/if}
    <div class="gtb gbodymd">{#if x.body}<Markdown text={ghDoc(x.body, x.repo)} repo={x.repo} />{:else}<p class="gempty sm">{WG.noBody}</p>{/if}</div>
    <Timeline events={x.events} repo={x.repo} />
    <div class="gbox">
      <textarea class="field" rows="3" bind:value={text} placeholder={WG.commentPlaceholder} aria-label={WG.commentPlaceholder}></textarea>
      <div class="gkeys end">
        {#if onGithub}<button class="btn out k" onclick={() => openLink(x!.url)}><Icon name="external-link" size={15} />{WG.openOnGithub}</button>{/if}
        <span class="sp"></span>
        <button class="btn pri k" aria-disabled={!text.trim()} aria-busy={r.doing === 'comment'} onclick={send}><Icon name="message-square" size={15} />{WG.commentKey}</button>
      </div>
    </div>
  </div>
{:else if failed}
  <p class="gempty">{failed}</p>
{:else}
  <GitSkeleton label={WG.loading} detail />
{/if}

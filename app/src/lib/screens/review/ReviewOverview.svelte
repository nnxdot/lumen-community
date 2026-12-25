<script lang="ts">
  import { useApp } from '../../state/context';
  import { openLink } from '../../state/link';
  import Icon from '../../ui/Icon.svelte';
  import { WRV } from '../../words-r28-review';
  import { age } from '../../time';
  import { attention } from './attention';
  import { agentOfThread, boardLists, pages, rv } from './board.svelte';
  import { lists } from './rows';
  import './review.css';

  const app = useApp();
  const board = $derived(boardLists(app));
  const groups = $derived(attention(board.needs));
  const selected = $derived.by(() => {
    if (!rv.open || rv.problem) return;
    const current = pages.extra
      ? lists(pages.extra, [], rv.repo, agentOfThread(app), id => app.agentName(id))
      : board;
    return current[rv.tab].find(r => r.key === rv.open)
      ?? (rv.tab === 'needs' && rv.more ? board.quiet.find(r => r.key === rv.open) : undefined);
  });
  const item = $derived(selected?.pr ?? selected?.issue ?? selected?.alert);
</script>

<section class="rv-overview" aria-label="GitHub Review">
  {#if selected && item}
    <span class="rv-kicker"><Icon name={selected.icon} />{item.repo} #{item.number}</span>
    <h2 class="bidi">{selected.title}</h2>
    <p>{selected.status} · {age(selected.at, app.minute)}</p>
    {#if selected.pr}
      {@const pr = selected.pr}
      <p>{pr.head} → {pr.base}</p>
      <p>+{pr.add} / −{pr.del} · @{pr.author}</p>
      {#each pr.failing ?? [] as check}<p>{check.name}</p>{/each}
    {:else if selected.issue}
      <p>@{selected.issue.author} · {selected.issue.comments} {selected.issue.comments === 1 ? 'comment' : 'comments'}</p>
      {#if selected.issue.labels?.length}<p>{selected.issue.labels.join(' · ')}</p>{/if}
    {:else if selected.alert}
      <p>{selected.alert.path ?? selected.alert.package ?? ''}</p>
    {/if}
    <button class="btn out k" onclick={() => item && openLink(item.url)}><Icon name="external-link" />Open on GitHub</button>
  {:else}
    <span class="rv-kicker"><Icon name="git-pull-request" />{rv.repo ?? WRV.allRepos}</span>
    <h2>GitHub Review</h2>
    {#if rv.problem}
      <p>{rv.problem === 'signed-out' ? 'Sign in to see GitHub activity.' : rv.problem === 'missing' ? WRV.missing : WRV.failed}</p>
    {:else if !rv.board}
      <p>{WRV.reading}</p>
    {:else}
      {#each groups as group (group.title)}
        <div class="rv-digest">
          <strong><Icon name={group.icon} />{group.title} · {group.rows.length}</strong>
          <p class="bidi">{group.rows[0].title}</p>
          <small>{group.rows[0].status}{#if group.rows[0].place} · {group.rows[0].place}{/if}</small>
        </div>
      {:else}
        <p>{!rv.board.repos.length ? WRV.noRepos : board.quiet.length ? WRV.more(board.quiet.length) + ' · ' + WRV.moreWhy : WRV.nothing}</p>
      {/each}
      <small>{WRV.read(age(rv.board.at, app.minute))}</small>
    {/if}
  {/if}
</section>

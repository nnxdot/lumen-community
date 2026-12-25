<script lang="ts">
  // The merge conflict resolver (PANELS-15): what is stopped and what it brings into what, then each conflicted file
  // with each conflict's two sides (and what both started from, where git wrote it) to pick from: ours, theirs, or
  // both. A file that cannot be shown keeps one side whole. Then Finish it (git commits the merge or goes on), Abort
  // (asked first), or hand the conflicts to the thread's agent.
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import Path from '../../ui/Path.svelte';
  import Ask from '../Ask.svelte';
  import type { ConflictFile, ConflictPick } from '../../protocol/types-github';
  import { repoOf } from './repo.svelte';
  import { WG } from './words-git';

  let { phone = false }: { phone?: boolean } = $props();
  const app = useApp();
  const r = repoOf(app);
  const c = $derived(r.conflicts);
  let picks = $state<Record<string, (ConflictPick | undefined)[]>>({});
  let aborting = $state(false);
  const partsOf = (f: ConflictFile) => f.parts.filter((p) => !p.same);
  const ready = (f: ConflictFile) => f.conflicts > 0 && partsOf(f).every((_, i) => picks[f.path]?.[i]);
  function pick(f: ConflictFile, i: number, p: ConflictPick) {
    const a = [...(picks[f.path] ?? [])];
    a[i] = p;
    picks = { ...picks, [f.path]: a };
  }
  async function save(f: ConflictFile, side?: 'ours' | 'theirs') {
    const x = await r.act(`resolve:${f.path}`, () => app.engine.call('git.resolve', { ...r.place, path: f.path, seen: f.seen, ...(side ? { side } : { picks: picks[f.path] as ConflictPick[] }) }), [], WG.saved(f.path.split('/').pop() ?? f.path));
    if (x) r.conflicts = x;
  }
  async function end(how: 'continue' | 'abort') {
    const ok = await r.act(how, () => app.engine.call('git.mergeEnd', { ...r.place, end: how }), ['branches', 'history'], how === 'abort' ? WG.aborted : WG.finished);
    if (ok) {
      await r.readConflicts();
      r.item = null;
    }
  }
  // The thread to hand the conflicts to: the one the place was opened from, else the project's newest.
  const thread = $derived(
    r.threadId ??
      [...app.shells.values()].filter((s) => s.projectId === r.projectId && !s.worktree).sort((a, b) => b.updatedAt - a.updatedAt)[0]?.id,
  );
  async function toAgent() {
    if (!thread || !c) return;
    const ok = await r.act('agent', () => app.engine.call('thread.send', { id: thread, text: WG.toAgentText(c.files.map((f) => f.path)) }), [], WG.sentToAgent);
    if (ok) {
      app.view = 'item';
      if (app.layout === 'phone') app.pushPage(thread, 'thread');
      else app.select(thread, 'thread');
    }
  }
  const PICK3: ConflictPick[] = ['ours', 'theirs', 'both'];
  const PICK4: ConflictPick[] = ['ours', 'theirs', 'both', 'base'];
  const line = (l: string) => (l === '' ? ' ' : l);
</script>

{#if c?.op}
  <div class="gpage">
    <h2 class="gtitle">{WG.stopped[c.op]}</h2>
    <p class="gmeta"><span class="ell mono">{WG.bringing(c.theirs, c.ours)}</span></p>
    <div class="gkeys">
      <button class="btn pri k" aria-disabled={c.files.length > 0} data-tip={c.files.length ? WG.conflictFiles(c.files.length) : undefined} aria-busy={r.doing === 'continue'} onclick={() => !c.files.length && end('continue')}><Icon name="check" size={15} />{WG.finishMerge[c.op]}</button>
      <button class="btn out k" aria-disabled={!thread} data-tip={thread ? undefined : WG.noThreadForAgent} onclick={toAgent}><Icon name="send" size={15} />{WG.toAgent}</button>
      <button class="btn danger k" onclick={() => (aborting = true)}>{WG.abort}…</button>
    </div>
    {#if !c.files.length}<p class="gnote">{WG.conflictsNone}</p>{/if}
    {#each c.files as f (f.path)}
      <div class="gcf" class:touch={phone}>
        <div class="gcfh"><Icon name="file" size={15} /><Path path={f.path} /><span class="sp"></span><span class="tm">{f.conflicts ? WG.conflictCount(f.conflicts) : ''}</span></div>
        {#if f.why}
          <p class="gnote">{WG.why[f.why] ?? f.why}</p>
          <div class="gkeys">
            <button class="btn out k" aria-busy={r.doing === `resolve:${f.path}`} onclick={() => save(f, 'ours')}>{WG.wholeOurs}</button>
            <button class="btn out k" onclick={() => save(f, 'theirs')}>{WG.wholeTheirs}</button>
          </div>
        {:else}
          {@const cs = partsOf(f)}
          {#each f.parts as p, k (k)}
            {#if p.same}
              <pre class="gsame">{p.same.slice(-3).map(line).join('\n')}</pre>
            {:else}
              {@const i = f.parts.slice(0, k).filter((x) => !x.same).length}
              {@const chosen = picks[f.path]?.[i]}
              <div class="gcx">
                <div class="gcxh"><b>{WG.conflictN(i + 1, cs.length)}</b></div>
                <div class="gsides">
                  <button class="gside k" class:on={chosen === 'ours' || chosen === 'both'} aria-pressed={chosen === 'ours'} onclick={() => pick(f, i, 'ours')}>
                    <span class="gsl">{WG.oursLabel(c.ours)}</span>
                    <pre>{(p.ours ?? []).map(line).join('\n') || ' '}</pre>
                  </button>
                  <button class="gside k" class:on={chosen === 'theirs' || chosen === 'both'} aria-pressed={chosen === 'theirs'} onclick={() => pick(f, i, 'theirs')}>
                    <span class="gsl">{WG.theirsLabel(c.theirs)}</span>
                    <pre>{(p.theirs ?? []).map(line).join('\n') || ' '}</pre>
                  </button>
                </div>
                <div class="seg3 gpick" role="radiogroup" aria-label={WG.conflictN(i + 1, cs.length)}>
                  {#each p.base ? PICK4 : PICK3 as x (x)}
                    <button class="k" class:on={chosen === x} role="radio" aria-checked={chosen === x} onclick={() => pick(f, i, x)}>{x === 'ours' ? WG.ours : x === 'theirs' ? WG.theirs : x === 'both' ? WG.both : WG.base}</button>
                  {/each}
                </div>
              </div>
            {/if}
          {/each}
          <div class="gkeys end"><span class="sp"></span><button class="btn pri k" aria-disabled={!ready(f)} aria-busy={r.doing === `resolve:${f.path}`} onclick={() => ready(f) && save(f)}><Icon name="check" size={15} />{WG.save}</button></div>
        {/if}
      </div>
    {/each}
  </div>
  {#if aborting}<Ask title={WG.abortAsk[c.op]} text={WG.abortText} yes={WG.abort} danger onYes={() => ((aborting = false), end('abort'))} onDone={() => (aborting = false)} />{/if}
{:else}
  <div class="gpage"><p class="gempty">{WG.nothingStopped}</p></div>
{/if}

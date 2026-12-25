<script module lang="ts">
  /** Each reply's own prefix for its footnotes' anchors (two replies on a page never share one). */
  let replies = 0;
  /** Round 18 (github): the chips' module, asked once (each import() call scans the whole page for a nonce). */
  let chipsP: Promise<typeof import('../screens/git/gh-chips')> | null = null;
</script>

<script lang="ts">
  // An agent's reply. While it streams, only its last block is read again and drawn again: the blocks before it
  // keep their objects, and a keyed list leaves them alone.
  // Round 9 (THREAD-01, 13, 16, 17): tables, task lists, nested lists, callouts, struck words, pictures, math,
  // diagrams and charts. What is heavy (math, diagrams, charts, pictures and their viewer) is in modules of its own,
  // loaded the first time a reply has one (Rich.svelte); nothing from a reply runs as a script or reaches the network.
  import { MdStream, parseWhole, type Block, type Inline, type Item, type List, type Vis } from './parse';
  import CopyCode from './CopyCode.svelte';
  import { fenceInfo } from '../code/fence';
  import Icon from '../ui/Icon.svelte';
  import CodeBlock from '../code/CodeBlock.svelte';
  import { motionPrefs } from '../motion/preferences.svelte';
  import { Arrive, type Piece } from './arrive';
  import { Pace } from './pace';
  import { onDestroy, untrack } from 'svelte';
  import './stream.css';
  import { useApp } from '../state/context';
  import { RICH_LANGS, WR } from './words-reply';
  // Round 18 (lane open): a visual is drawn at once once its parts are loaded, and until then holds a quiet block of
  // its size, never its source (parts.svelte.ts, VisWait.svelte).
  import { parts, needs, ready, blockKey, keep, keepWidth, sizeOf } from './parts.svelte';
  import VisWait from './VisWait.svelte';
  import './open.css';
  import { repoOfRemote } from '../screens/git/gh-ref';
  import { pathAt, type PathRef } from '../screens/files/path-ref';
  import { askPaths, pathFound } from '../screens/files/path-links.svelte';
  import './reply.css';
  import './md-more.css';
  import '../screens/files/path-links.css';

  // `repo`: whose `#123` a short form names (a GitHub page's own words); else the thread's project's repository.
  let { text, streaming = false, thread, repo, entry='' }: { entry?:string; text: string; streaming?: boolean; thread?: string; repo?: string } = $props();
  const app = useApp();
  // The thread a reply's pictures are read from: the one it is drawn in.
  const tid = $derived(thread ?? app?.detail?.id);
  const lay = $derived(app?.layout ?? 'computer');
  // Round 16 (ghlinks): a short `#123` links only where the project is on GitHub, from what the app knows (nothing is
  // fetched to draw it).
  const ghRepo = $derived.by(() => {
    if (repo) return repo;
    const pid = tid ? app?.shells.get(tid)?.projectId : undefined;
    return pid ? (app.project(pid)?.repo ?? repoOfRemote(app.git.get(pid)?.remote)) : null;
  });
  // Narrow tables repeat the column name without duplicating links or footnote IDs.
  function columnLabel(items: Inline[]): string {
    return items.map((x) => {
      if ('c' in x) return columnLabel(x.c);
      if (x.t === 'path' && x.w) return columnLabel(x.w);
      if (x.t === 'img') return x.alt;
      return x.t === 'br' ? ' ' : x.v;
    }).join('');
  }

  const stream = new MdStream();
  const uid = `md${++replies}`;
  // Round 17: a <details> opens and closes with Enter and Space as a button does (the window's own keys take Enter
  // before the page's default would).
  function fold(e: KeyboardEvent) {
    if (e.key !== 'Enter' && e.key !== ' ') return;
    e.preventDefault();
    e.stopPropagation();
    const d = (e.currentTarget as HTMLElement).parentElement as HTMLDetailsElement;
    d.open = !d.open;
  }
  // Round 17: a footnote's mark goes to its note, and the note's way back to the mark (in the reply, not the address).
  function jump(e: MouseEvent) {
    const id = (e.currentTarget as HTMLAnchorElement).getAttribute('href')?.slice(1);
    const to = id ? document.getElementById(id) : null;
    if (!to) return;
    e.preventDefault();
    to.scrollIntoView({ block: 'nearest' });
    to.focus({ preventScroll: true });
  }
  // A reply that streamed here ends on the same blocks (closed with the end of the text), so nothing is read or
  // drawn again when it finishes; one that arrived finished is read whole once.
  let streamed = false;
  // r18-stream: the words drawn at a steady pace (pace.ts): `paced` is what is drawn while the reply streams, and
  // for the moment after it ends while the pace catches up. Under reduced motion or Effects: Off, each event at once.
  const text0 = untrack(() => text);
  let paced = $state(text0);
  const pace = new Pace(text0, (t) => (paced = t));
  let catching = $state(false);
  let was = untrack(() => streaming);
  $effect(() => {
    const t = text,
      s = streaming;
    if (s || catching) void motionPrefs.stream;
    untrack(() => {
      const ending = was && !s;
      was = s;
      if (!s && !ending && !catching) return pace.reset(t);
      if (still()) {
        pace.reset(t);
        catching = false;
        return;
      }
      pace.feed(t, !s);
      if (!s) catching = pace.behind;
    });
  });
  $effect(() => {
    void paced;
    if (catching && !pace.behind) catching = false;
  });
  onDestroy(() => pace.stop());
  // What is read: the paced text while it streams or catches up. Round 18 (steady): also in the draw the reply ends
  // in, which comes before the effect above has fed the pace its end and set `catching` (`was` is still true then).
  // Read as ended there, with the pace behind, the next paced read was shorter than that one, so the stream started
  // over and every block, each drawn card with it, was made again (r18thread, now and then).
  const writing = $derived(streaming || catching || (was && paced !== text));
  const blocks: Block[] = $derived.by(() => {
    if (writing) {
      streamed = true;
      return stream.update(paced);
    }
    // Round 17: a reply with link definitions or footnotes is read whole once it ends, so each finds its label.
    return streamed && !/^ {0,3}\[[^\]\n]+\]:/m.test(text) ? stream.update(text + '\n\n', true) : parseWhole(text);
  });
  // r18-stream: a calm caret at the end while words come (stream.css); it goes a moment after the last of them, so a
  // reply that waits on a tool shows none, and nothing runs while nothing changes.
  let caret = $state(false);
  let caretOff = 0;
  // Only for words that came while it is drawn: a working reply opened (or drawn again) with no new words shows none
  // (fixb, round 18: it showed for 0.9 s on every draw, under a request too, and r12mica's two pictures differed).
  let caretFrom = untrack(() => paced);
  $effect(() => {
    const now = paced;
    if (!writing) {
      caret = false;
      caretFrom = now;
      return;
    }
    if (now === caretFrom) return;
    caretFrom = now;
    caret = true;
    clearTimeout(caretOff);
    caretOff = window.setTimeout(() => (caret = false), 900);
  });
  onDestroy(() => clearTimeout(caretOff));
  // The words an event added fade in (POLISH.md 73, arrive.ts), only while the reply streams here; never under reduced
  // motion or Effects: Off. `settled` draws the last block plain again once its runs have faded.
  const arrive = new Arrive();
  let settled = $state(0);
  const still = () => !motionPrefs.stream || document.documentElement.dataset.effects === 'off' || matchMedia('(prefers-reduced-motion: reduce)').matches;
  // Keep pacing, but avoid dozens of overlapping word fades during fast output.
  let previousBlocks: Block[] | undefined;
  let lastArrival = -Infinity;
  let quietUntil = -Infinity;
  const shown: Block[] = $derived.by(() => {
    void settled;
    if (!writing) return blocks;
    const now = performance.now();
    if (blocks !== previousBlocks) {
      if (now - lastArrival < 45) quietUntil = now + 160;
      lastArrival = now;
      previousBlocks = blocks;
    }
    return arrive.view(blocks, now < quietUntil || still());
  });
  const ended = () => arrive.settle() && settled++;
  const isLast = (b: Block) => b === shown[shown.length - 1];
  // Round 16 (ghlinks): the paths the reply names, asked of the engine in one call once it is written; each is a link
  // once the engine says it is there.
  function pathsOf(bs: Block[]): string[] {
    const out: string[] = [];
    const walk = (xs: readonly Inline[]) => {
      for (const x of xs) {
        if (x.t === 'path') out.push(x.ref.path);
        else if ('c' in x) walk(x.c);
      }
    };
    const items = (l: Item[]) => l.forEach((it) => (walk(it.c), it.more && blocks(it.more), it.sub && items(it.sub.items)));
    const blocks = (bs: Block[]) => {
    for (const b of bs) {
      if (b.t === 'ul' || b.t === 'ol') items(b.items);
      else if (b.t === 'table') [b.head, ...b.rows].forEach((r) => r.forEach(walk));
      else if (b.t === 'code' && !RICH_LANGS.has(b.lang.toLowerCase())) for (const l of b.v.split('\n')) { const r = pathAt(l); if (r) out.push(r.path); }
      else if (b.t === 'details') (b.sum && walk(b.sum), blocks(b.blocks));
      else if (b.t === 'fn') b.notes.forEach((n) => (walk(n.c), n.blocks && blocks(n.blocks)));
      else if (b.t === 'quote' && b.blocks) blocks(b.blocks);
      else if ('c' in b) walk(b.c);
    }
    };
    blocks(bs);
    return out;
  }
  $effect(() => {
    if (streaming || !tid || !app) return;
    const ps = pathsOf(blocks);
    if (ps.length) askPaths(app, tid, ps);
  });
  // Round 17 (github): a finished message's GitHub links as chips (screens/git/gh-chips.ts, loaded only for one).
  let md = $state<HTMLElement>();
  $effect(() => {
    if (!streaming && md && app && /github\.com\/|\w\/[\w.-]+#\d/.test(text)) void (chipsP ??= import('../screens/git/gh-chips')).then((m) => md && m.chips(app, md));
  });
  const there = (r: PathRef) => {
    const f = pathFound(tid, r.path);
    return f && f.kind !== 'none' ? f : null;
  };
  // A code block whose lines include one whole path there: those lines are links, the block drawn plain.
  const blockPaths = (v: string) => {
    const ls = v.split('\n').map((l) => {
      const r = pathAt(l);
      return r && there(r) ? r : null;
    });
    return ls.some(Boolean) ? ls : null;
  };
  // Every picture of the reply, in order: the viewer opens on one with the others a key away.
  const pics = $derived(
    blocks.flatMap((b) => (b.t === 'pics' ? b.items : b.t === 'p' ? b.c.flatMap((x) => (x.t === 'img' ? [{ src: x.src, alt: x.alt }] : [])) : [])),
  );
</script>

{#snippet inl(items: Piece[])}{#each items as x, i (x.t === 'arr' ? x.k : i)}{#if x.t === 'text'}{x.v}{:else if x.t === 'arr'}<span class="arr" style:animation-delay={x.d ? -x.d + 'ms' : null} onanimationend={ended}>{#if x.code}<code>{x.v}</code>{:else}{x.v}{/if}</span>{:else if x.t === 'code'}<code>{x.v}</code>{:else if x.t === 'strong'}<strong>{@render inl(x.c)}</strong>{:else if x.t === 'em'}<em>{@render inl(x.c)}</em>{:else if x.t === 'del'}<del>{@render inl(x.c)}</del>{:else if x.t === 'tip'}<span class="mdtip" data-tip={x.tip}>{@render inl(x.c)}</span>{:else if x.t === 'kbd'}<kbd>{@render inl(x.c)}</kbd>{:else if x.t === 'sub'}<sub>{@render inl(x.c)}</sub>{:else if x.t === 'sup' && x.fn}<sup class="md-fnref"><a href="#{uid}-fn-{x.fn}" id="{uid}-fnref-{x.fn}-{x.sub ?? 0}" aria-label={WR.footnote(x.fn)} onclick={jump}>{x.fn}</a></sup>{:else if x.t === 'sup'}<sup>{@render inl(x.c)}</sup>{:else if x.t === 'link'}{#if x.href || ghRepo}<a href={x.href || `https://github.com/${ghRepo}/issues/${x.num}`} title={x.title ? `${x.title}\n${x.href}` : x.href || null} target="_blank" rel="noreferrer noopener">{@render inl(x.c)}</a>{#if x.to}<span class="md-goes">{WR.goesTo(x.to)}</span>{/if}{:else}{@render inl(x.c)}{/if}{:else if x.t === 'path'}{@const f = there(x.ref)}{#if f}<a class="plink" class:pcode={x.code} href="#{encodeURIComponent(x.ref.path)}" data-path={x.ref.path} data-line={x.ref.line} data-col={x.ref.col} data-tid={tid} data-kind={f.kind}>{#if x.code}<code>{x.v}</code>{:else if x.w}{@render inl(x.w)}{:else}{x.v}{/if}</a>{:else if x.code}<code>{x.v}</code>{:else if x.w}{@render inl(x.w)}{:else}{x.v}{/if}{:else if x.t === 'br'}<br />{:else if x.t === 'math'}{@const mk = blockKey(lay, 'imath', x.v)}{#if ready(['rich', 'math'])}{@const R = parts.rich.c!}<span class="visw-i" {@attach keepWidth(mk)}><R kind="math-inline" v={x.v} display={!!x.display} /></span>{:else if sizeOf(mk)}<span class="vis-wait-i vis-wait-w" aria-hidden="true" style:width="{sizeOf(mk)![0]}px">{'\u00a0'}</span>{:else}<span class="vis-wait-i" aria-hidden="true">{x.v}</span>{/if}{:else if x.t === 'img'}{#if ready(['rich'])}{@const R = parts.rich.c!}<R kind="pic-inline" src={x.src} alt={x.alt} thread={tid} siblings={pics} />{:else}<span class="mdpic-wait">{x.alt || x.src}</span>{/if}{/if}{/each}{/snippet}

{#snippet visuals(vs: Vis[] | undefined)}{#if vs}{#each vs as x, k (k)}{@render vis(x.lang, x.v, false,k)}{/each}{/if}{/snippet}

{#snippet vis(lang: string, v: string, open: boolean, position:number)}
  {@const kind = open ? '' : blockKey(lay, lang, v)}
  <div class="visw" {@attach keep(kind)}>{#if ready(needs(lang, v))}{@const R = parts.rich.c!}<R kind="code" scope={entry+":"+position} {lang} {v} thread={tid} {open} />{:else}<VisWait k={kind} {lang} {v} layout={lay} />{/if}</div>
{/snippet}

{#snippet list(l: List | { ordered: boolean; start: number; items: Item[]; loose?: true })}
  {#if l.ordered}
    <ol start={l.start} class:md-loose={l.loose}>{#each l.items as it, i (i)}{@render item(it)}{/each}</ol>
  {:else}
    <ul class:md-tasks={l.items.some((x) => x.check !== undefined)} class:md-loose={l.loose}>{#each l.items as it, i (i)}{@render item(it)}{/each}</ul>
  {/if}
{/snippet}
{#snippet item(it: Item)}
  <li class:md-task={it.check !== undefined} class:md-done={it.check}>
    {#if it.check !== undefined}<span class="md-box" role="img" aria-label={it.check ? WR.done : WR.notDone}>{#if it.check}<svg viewBox="0 0 12 12" aria-hidden="true"><path d="M2.5 6.2 5 8.6 9.6 3.6" /></svg>{/if}</span>{/if}<span class="md-li">{@render inl(it.c)}</span>
    {@render visuals(it.vis)}
    {#if it.more}{#each it.more as m (m.id)}{@render blk(m)}{/each}{/if}
    {#if it.sub}{@render list(it.sub)}{/if}
  </li>
{/snippet}

{#snippet blk(b: Block, position=0)}
    {#if b.t === 'p'}
      {#if !b.vis || b.c.some((x) => x.t !== 'text' || x.v.trim())}<p class:cut={b.cut} class:cont={b.cont}>{@render inl(b.c)}</p>{/if}
      {@render visuals(b.vis)}
    {:else if b.t === 'h'}
      <h3 data-l={b.level}>{@render inl(b.c)}</h3>
    {:else if b.t === 'ul' || b.t === 'ol'}
      {@render list({ ordered: b.t === 'ol', start: b.start, items: b.items, loose: b.loose })}
    {:else if b.t === 'quote'}
      {#if b.call}
        <div class="md-call c-{b.call}" role="note">
          <div class="md-callh"><svg viewBox="0 0 16 16" aria-hidden="true">{#if b.call === 'warning' || b.call === 'caution'}<path d="M8 2.2 14.3 13.3H1.7z" /><path d="M8 6.6v3.2M8 11.6v.1" />{:else}<circle cx="8" cy="8" r="6.2" /><path d="M8 7.3v4M8 4.8v.1" />{/if}</svg>{WR.callout[b.call]}</div>
          <div class="md-callb">{#if b.blocks}{#each b.blocks as q (q.id)}{@render blk(q)}{/each}{:else}{@render inl(b.c)}{/if}</div>
        </div>
      {:else if b.blocks}
        <blockquote>{#each b.blocks as q (q.id)}{@render blk(q)}{/each}</blockquote>
      {:else}
        <blockquote>{@render inl(b.c)}</blockquote>
      {/if}
    {:else if b.t === 'fn' && b.foot}
      <!-- Round 17: footnotes at the foot, each with its way back to its marks. -->
      <section class="md-fns" aria-label={WR.footnotes}>
        <ol>
          {#each b.notes as f (f.label)}
            <li id="{uid}-fn-{f.n}" tabindex="-1" value={f.n}>
              {#if f.blocks}{#each f.blocks as q (q.id)}{@render blk(q)}{/each}{:else}<p>{@render inl(f.c)}</p>{/if}
              <span class="md-fnbacks">{#each Array.from({ length: f.backs || 1 }) as _, k (k)}<a class="md-fnback" href="#{uid}-fnref-{f.n}-{k}" aria-label={WR.fnBack(f.n)} onclick={jump}><svg viewBox="0 0 12 12" aria-hidden="true"><path d="M9.5 3v3.2a1.6 1.6 0 0 1-1.6 1.6H3" /><path d="M5.2 5.6 3 7.8l2.2 2.2" /></svg></a>{/each}</span>
            </li>
          {/each}
        </ol>
      </section>
    {:else if b.t === 'fn'}
      {#each b.notes as f (f.label)}<div class="md-fn"><sup>{f.n || f.label}</sup> {#if f.blocks}{#each f.blocks as q (q.id)}{@render blk(q)}{/each}{:else}{@render inl(f.c)}{/if}</div>{/each}
    {:else if b.t === 'details'}
      <!-- Round 17: <details> folds, as GitHub draws it; its summary is the line that opens it. -->
      <details class="md-det" open={b.open}>
        <summary onkeydown={fold}><svg class="md-detm" viewBox="0 0 12 12" aria-hidden="true"><path d="M4.5 2.8 7.7 6l-3.2 3.2" /></svg><span>{#if b.sum?.length}{@render inl(b.sum)}{:else}{WR.details}{/if}</span></summary>
        <div class="md-detb">{#each b.blocks as q (q.id)}{@render blk(q)}{/each}</div>
      </details>
    {:else if b.t === 'html'}
      <!-- Round 17: HTML that isn't one of GitHub's few drawn tags is shown as its text. -->
      <p class="md-raw">{b.v}</p>
    {:else if b.t === 'table'}
      {@const labels = b.head.map(columnLabel)}
      <div class="mdt" class:wide={b.head.length >= 3} class:dense={b.head.length > 6} role="region" aria-label={WR.table} tabindex="-1">
        <table>
          <thead><tr>{#each b.head as c, k (k)}<th scope="col" class={b.align[k] || null}>{@render inl(c)}</th>{/each}</tr></thead>
          <tbody>{#each b.rows as r, j (j)}<tr>{#each r as c, k (k)}<td data-label={labels[k]} class={b.align[k] || null}>{@render inl(c)}</td>{/each}</tr>{/each}</tbody>
        </table>
      </div>
    {:else if b.t === 'code' && /^addon:/i.test(b.lang)}
      {#await import('../addons/screens/AddonCard.svelte')}<pre><code>{b.v}</code></pre>{:then C}<C.default lang={b.lang} v={b.v} thread={tid} open={streaming && isLast(b)} />{/await}
    {:else if b.t === 'code' && RICH_LANGS.has(b.lang.toLowerCase())}
      {@render vis(b.lang.toLowerCase(), b.v, writing && isLast(b),position)}
    {:else if b.t === 'code'}
      {@const pl = blockPaths(b.v)}
      {@const info = fenceInfo(b.lang)}
      <div class="code39">
      <div class="fence-head">
        <Icon name="file" size={15} />
        {#if info.file}<bdi class="fence-file" title={info.file}>{info.file}</bdi>{/if}
        <span class="fence-lang">{info.label}</span>
        <CopyCode text={b.v}/>
      </div>
      {#if pl}
        {@const codeLines = b.v.split('\n')}
        <pre class="mdpaths"><code>{#each codeLines as ln, k (k)}{#if pl[k]}{@const r = pl[k]!}<a class="plink" href="#{encodeURIComponent(r.path)}" data-path={r.path} data-line={r.line} data-col={r.col} data-tid={tid} data-kind={there(r)?.kind}>{ln}</a>{:else}{ln}{/if}{#if k < codeLines.length - 1}{'\n'}{/if}{/each}</code></pre>
      {:else}
        <pre><code><CodeBlock text={b.v} lang={info.syntax} /></code></pre>
      {/if}
      </div>
    {:else if b.t === 'math'}
      {@const kind = blockKey(lay, 'math', b.v)}
      <div class="visw" {@attach keep(kind)}>{#if ready(['rich', 'math'])}{@const R = parts.rich.c!}<R kind="math" v={b.v} />{:else}<VisWait k={kind} lang="math" v={b.v} layout={lay} />{/if}</div>
    {:else if b.t === 'pics'}
      {@const src = b.items.map((x) => x.src).join('\n')}
      {@const kind = blockKey(lay, 'pics', src)}
      <div class="visw" {@attach keep(kind)}>{#if ready(needs('pics', src, b.items.length > 1))}{@const R = parts.rich.c!}<R kind="pics" items={b.items} thread={tid} siblings={pics} />{:else}<VisWait k={kind} lang="pics" v={src} layout={lay} />{/if}</div>
    {:else if b.t === 'hr'}
      <hr />
    {/if}
{/snippet}

<div class="md" class:md-writing={caret && writing} bind:this={md}>
  {#each shown as b,i (b.id)}{@render blk(b,i)}{/each}
</div>

<script lang="ts" module>
  /** r12-activity: a turn with more rows than this shows its last SHOWN, and "Show N earlier steps" above them. */
  export const LONG = 12;
  export const SHOWN = 5;
  import { SvelteMap } from 'svelte/reactivity';
  /** r12-activity (6): the edits opened to their change, by thread and step, while the app runs. */
  const OPENED = new SvelteMap<string, boolean>();
</script>

<script lang="ts">
  // What an agent did (r12-activity, concept 1, "the quiet list"): one row per step in one grey icon column, its words,
  // and a time in a right column only at a second or more. Reads one after another are one row ("Read 3 files" and
  // their names); a step's small detail only where it isn't its title again (a search names its query, a fetch its
  // address once); an edit's counts after its path. The running step is a row with its live time and its last line;
  // a failed one keeps its red line and its log. A long turn shows its last few rows and "Show N earlier steps". A
  // sub-agent's own steps sit under its step, indented. An edit or a write that carries its own change opens to it
  // (THREAD-02, HELPERS.md).
  import { tick, type Component } from 'svelte';
  import type { Step } from '../protocol/types';
  import { editCounts } from './thread/changes';
  import Icon from '../ui/Icon.svelte';
  import { useApp } from '../state/context';
  import { duration } from '../time';
  import { n0 } from '../words';
  import { WSO } from '../words-steps-open';
  import { WQ } from '../words-quiet';
  import { WR17 } from './compose/words-r17';
  import './steps/r17-think.css';
  import '../tools/icons-tools';
  import Mark from '../ui/Mark.svelte';
  import { iconFor, mcpOf } from '../mcp-step';
  import { once } from '../tools/servers.svelte';
  import { look } from '../look.svelte';
  import { foldKey, stepLine, type StepLine } from './steps/stepline';
  import { WSL } from '../words-stepline';
  import { thinkingDetails } from './steps/detail.svelte';
  import { thinkingOf, thoughtParas } from './steps/thought';
  import { SvelteSet } from 'svelte/reactivity';
  import { fold as foldIn } from './steps/fold';
  import { readsWhole, wholeOf, type Whole } from './steps/path';
  import { WR26 } from '../words-r26-thread';
  import BoatStepMark from '../boat/BoatStepMark.svelte';
  import BoatCard from '../boat/BoatCard.svelte';
  import { imageRead } from './steps/image-read';
  import SavedStep from './steps/SavedStep.svelte';
  import { watchCut } from './steps/cut-watch';

  let {
    steps,
    thread,
    approved,
    recent = [],
    tail,
    live = false,
    failLog = true,
  }: {
    steps: readonly Step[];
    approved?: ReadonlyMap<Step, import('./thread/records.svelte').ReqRec>;
    thread?: string;
    recent?: readonly string[];
    tail?: { text: string; time: string; icon?: string };
    /** The turn works on screen: a running step shows its time as it grows. */
    live?: boolean;
    /** A failed step shows its log (off where the reply's failure card shows the same lines). */
    failLog?: boolean;
  } = $props();
  const app = useApp();
  // Round 16, lane mcp: a turn with an MCP step reads her servers' icons once (and follows them).
  $effect(() => {
    if (steps.some((x) => mcpOf(x))) once(app);
  });
  // Each kind's icon, all in the one grey (POLISH.md 10 made them colours; concept 1 makes them quiet). A failed,
  // denied or stopped step keeps its state's icon; running steps keep their own icons.
  const KIND: Partial<Record<Step['kind'], string>> = { read: 'eye', edit: 'pencil', write: 'file-plus', run: 'terminal', search: 'search', fetch: 'globe', think: 'circle-dashed', tool: 'server', agent: 'bot' };
  // Round 16, lane mcp: an MCP call's icon is the plug, beside its chip's letter.
  const icon = (s: Step): [string, string] => (s.state === 'failed' ? ['circle-x', 'bad'] : s.state === 'denied' ? ['circle-x', ''] : s.state === 'stopped' ? ['circle-pause', ''] : [mcpOf(s) ? 'tl-plug' : (KIND[s.kind] ?? 'check'), '']);
  // Steps with a parent that is here go under it; the rest stay at the top.
  const tree = $derived.by(() => {
    const ids = new Set(steps.map((s) => s.id));
    const kids = new Map<string, Step[]>();
    const top: Step[] = [];
    for (const s of steps) {
      if (s.parent && s.parent !== s.id && ids.has(s.parent)) {
        const l = kids.get(s.parent);
        if (l) l.push(s);
        else kids.set(s.parent, [s]);
      } else top.push(s);
    }
    return { top, kids };
  });
  // The rows: finished reads one after another are one row.
  // r17-subagents: the same tool call ended the same way, one after another, is one row with a count ("Lumen theme ·
  // tried 5 times, failed"); the row is the last of them, its reason the last one's.
  type Row = { s: Step; reads?: Step[]; reps?: number };
  const rows = $derived.by(() => {
    const out: Row[] = [];
    const lone = (s: Step) => s.kind === 'read' && s.state === 'ok' && !!s.path && !tree.kids.has(s.id);
    for (const s of tree.top) {
      const last = out.at(-1);
      const k = tree.kids.has(s.id) ? null : foldKey(s);
      if (last && lone(s) && lone(last.s)) (last.reads ??= [last.s]).push(s);
      else if (last && k && !last.reads && k === foldKey(last.s) && !tree.kids.has(last.s.id)) out[out.length - 1] = { s, reps: (last.reps ?? 1) + 1 };
      else out.push({ s });
    }
    return out;
  });
  // The edits opened to their change, kept for the thread while the app runs (r12-activity, 6). The change's view (with
  // the code's colours) loads when one first opens: these steps are also on the first screen (what an agent did before
  // asking), the diff is not. Opened, the change's card takes the row's place, its head the row's words and its tools.
  const tid = $derived(thread ?? app.detail?.id ?? '');
  const canView = $derived(!!thread && !!tid && !app.guest && app.has('reply-files'));
  async function viewImage(path: string) {
    const id = tid;
    const list = recent;
    const { openStream } = await import('../media/stream-view');
    if (tid === id && canView) openStream(app, id, path, list);
  }
  const okey = (s: Step) => `${tid}\u0000${s.id}`;
  // A long turn: its last rows, and any failed one before them, until the person asks for all. Round 26 (item 4): her
  // "Show earlier steps" is kept for the thread as the rest of her folds are, not in the row the list may unmake.
  const allKey = $derived(steps[0] ? `a\u0000${okey(steps[0])}` : '');
  const all = $derived(!!allKey && !!OPENED.get(allKey));
  const cut = $derived(!all && rows.length > LONG);
  // Keep the most recent thought visible even after a run of tools pushes it out of the last five.
  const latestThought = $derived(cut && thinkingDetails.on ? rows.findLastIndex(r => r.s.kind === 'think') : -1);
  const omitted = (r: (typeof rows)[number], i: number) => i < rows.length - SHOWN && i !== latestThought && r.s.state !== 'failed';
  const seen = $derived(cut ? rows.filter((r, i) => !omitted(r, i)) : rows);
  const hidden = $derived(cut ? rows.reduce((n, r, i) => omitted(r, i) ? n + (r.reads?.length ?? 1) : n, 0) : 0);
  // Round 26 (item 13): a path keeps its end (the file and the folders nearest it, the middle giving way), its whole in
  // its tip; pressed, the row opens to it in full on its own lines with a copy key. A command or a search that is cut
  // opens the same way. Which are cut is measured as they are drawn.
  const cuts = new SvelteSet<string>();
  // Round 29 (lane phone, 141): measured with every other row, once the page is laid out (steps/cut-watch.ts).
  function cutWatch(node: HTMLElement, id: string) {
    const stop = watchCut(
      node,
      () => [node, ...node.querySelectorAll<HTMLElement>('.pmd, .pbs')].some((x) => x.scrollWidth > x.clientWidth + 1),
      (c) => {
        if (c !== cuts.has(id)) {
          if (c) cuts.add(id);
          else cuts.delete(id);
        }
      },
    );
    return { destroy: stop };
  }
  const wkey = (s: Step) => `w\u0000${okey(s)}`;
  // Its tip is its whole (shown only where it is cut, ui/tips.ts); a "|" there would start a key's name.
  const tipOf = (wh: Whole) => wh.lines.join('\n').replaceAll('|', '\u01c0');
  let StepDiff = $state.raw<Component<{ step: Step; onfold: () => void; focus?: boolean }> | null>(null);
  const loadDiff = () => {
    if (!StepDiff) void import('./steps/StepDiff.svelte').then((m) => (StepDiff = m.default));
  };
  // The key pressed is gone once the row and its card trade places: the focus goes to the other's key.
  let focusId = $state('');
  function toggle(s: Step, open: boolean) {
    if (!open) loadDiff();
    const keyed = !!document.activeElement?.closest(`[data-sd="${CSS.escape(s.id)}"]`);
    focusId = keyed && !open ? s.id : '';
    OPENED.set(okey(s), !open);
    if (keyed && open) void tick().then(() => document.querySelector<HTMLElement>(`.qs button.sdt[data-sd="${CSS.escape(s.id)}"]`)?.focus());
  }
  // One opened before (this thread, earlier while the app ran) loads its view again.
  $effect(() => {
    if (!StepDiff && steps.some((s) => OPENED.get(okey(s)))) loadDiff();
  });
  // Round 17: a thought's whole thinking (the engine keeps it in `answer`; older ones only have their detail).
  const thinking = thinkingOf;
  const firstLine = (t: string | undefined) => (t ?? '').split('\n').map((l) => l.trim()).find(Boolean) ?? '';
  // A step's words: a search names its query (its title) where the engine gave one; a fetch its address.
  // Round 16, lane mcp: an MCP call reads as the other steps do, the server its first word and the tool after it
  // ("GitHub get issue"), a long server name shortened as a long path is, the raw name the line's tip.
  // r17-subagents: one function for these words and a sub-agent's card's (screens/steps/stepline.ts).
  const wordsOf = (s: Step): StepLine => stepLine(s);
  // A failed tool call's reason: a muted line under it, and in full when its row is opened.
  const whyOf = (s: Step) => (s.state === 'failed' && s.kind === 'tool' ? s.detail || firstLine(s.answer) : '');
  const whyFull = (s: Step) => (s.state === 'failed' && s.kind === 'tool' && (s.answer ?? '').trim() && (s.answer ?? '').trim() !== (s.detail ?? '').trim() ? s.answer!.trim() : '');
  // A helper's word under it: why it stopped, or what its end said, before its own detail; never its title again.
  const note = (s: Step, obj: string | undefined) => {
    const d = (s.state === 'stopped' && s.why ? s.why : s.background && s.state !== 'running' ? firstLine(s.answer) : '') || s.detail || '';
    return d && d !== obj && d !== s.path ? d : '';
  };
  // A time only at a second or more; a running step's grows while the turn works.
  const time = (s: Step) => (s.kind === 'think' && s.state !== 'running' && s.state !== 'stopped' && stepLine(s).timed ? '' : s.state === 'running' ? (live && app.now - s.startedAt >= 1000 ? duration(app.now - s.startedAt).replace(/\.\ds$/, 's') : '') : s.ms !== undefined && s.ms >= 1000 ? duration(s.ms) : '');
  const lastLine = (s: Step) => s.output?.findLast((l) => l.trim()) ?? '';
  const bad = (l: string) => /FAIL|✕|error|エラー/i.test(l);
</script>

{#snippet words(w: StepLine)}{w.verb}{#if w.obj}{' '}{#if w.mono}<span class="mono o">{w.obj}</span>{:else}<span class="o">{w.obj}</span>{/if}{/if}{#if w.tail}{' '}<span class="ft">{w.tail}</span>{/if}{/snippet}

{#snippet objIn(wh: Whole)}{#if wh.path}<span class="phd">{wh.path.head}</span>{#if wh.path.mid}<span class="pmd" class:pmn={wh.path.mid.length > 2}>{'\u200E' + wh.path.mid + '\u200E'}</span>{/if}<span class="pbs">{wh.path.base}</span>{:else}{wh.text}{/if}{/snippet}

{#snippet obj(s: Step, wh: Whole, wo: boolean, verb: string)}
  {#if s.detailEntry || wh.always || wo || cuts.has(s.id) || (canView && imageRead(s))}
    <button class="ob o obk k" class:mono={wh.mono} class:pth={!!wh.path} aria-expanded={wo} aria-label={wo ? WR26.hideWhole(`${verb} ${wh.text}`) : WR26.showWhole(`${verb} ${wh.text}`)} data-tip={tipOf(wh)} onclick={() => OPENED.set(wkey(s), !wo)} use:cutWatch={s.id}>{@render objIn(wh)}</button>
  {:else}
    <span class="ob o" class:mono={wh.mono} use:cutWatch={s.id}>{@render objIn(wh)}</span>
  {/if}
{/snippet}

{#snippet counts(s: Step)}
  {@const totals = editCounts(s)}
  {#if totals.add !== undefined}{' '}<span class="ad">+{n0(totals.add)}</span>{/if}{#if totals.del !== undefined}{' '}<span class="rm">−{n0(totals.del)}</span>{/if}
{/snippet}

{#snippet one(r: Row, depth: number)}
  {@const s = r.s}
  {@const w0 = wordsOf(s)}
  {@const w = r.reps && w0.tail ? { ...w0, tail: undefined } : w0}
  {@const [ic, cls] = icon(s)}
  {@const why = r.reads ? '' : whyOf(s)}
  {@const full = r.reads ? '' : whyFull(s)}
  {@const fk = `f\u0000${okey(s)}`}
  {@const whyOpen = !!full && !!OPENED.get(fk)}
  {@const d = r.reads || why ? '' : w.note !== undefined ? (w.note ?? '') : note(s, w.obj)}
  {@const change = !r.reads && !!s.diff?.length && (s.kind === 'edit' || s.kind === 'write')}
  {@const open = change && !!OPENED.get(okey(s))}
  {@const failed = s.state === 'failed'}
  {@const thought = !r.reads && s.kind === 'think' && (s.state !== 'running' || thinkingDetails.on) && !!thinking(s)}
  {@const thOpen = thought && (OPENED.get(okey(s)) ?? (thinkingDetails.on && !s.detailEntry))}
  {@const wl = failed && s.kind === 'run' && !r.reads && !change && !thought && !full ? { ...w, verb: WQ.failed, obj: s.command, mono: true, tail: undefined } : w}
  {@const wh = r.reads ? readsWhole(r.reads) : !change && !thought && !full ? wholeOf(s, wl) : null}
  {@const wo = !!wh && !!OPENED.get(wkey(s))}
  {@const image = canView ? (r.reads ? r.reads.findLast(imageRead) : imageRead(s) ? s : undefined) : undefined}
  {#if open && StepDiff}
    <div class="sdiw" in:foldIn><StepDiff step={s} focus={focusId === s.id} onfold={() => toggle(s, true)} /></div>
  {:else}
  {@const u = mcpOf(s)}
  {@const pic = u && ic === 'tl-plug' ? iconFor(u, look.dark) : null}
  <div class="e n-{s.state}" class:live={s.state === 'running'} class:grp={!!r.reads} class:quiet={w.quiet} class:says={!!why} data-mcp={u?.server} data-steps={r.reads?.length ?? r.reps ?? 1}>
    {#if image?.path}
      <button class="picture-key k" aria-label={'View image ' + image.path} data-tip={'View ' + image.path} onclick={() => viewImage(image.path!)}><Icon name="eye" size={15} /></button>
    {:else if s.state === 'running' && s.kind === 'think'}<Icon name="message-square-text" size={15} />{:else if pic}<img class="ic mcpi" src={pic} alt="" width="15" height="15" draggable="false" />{:else if u?.lumen && ic === 'tl-plug'}<Mark class="ic lmk" size={15} />{:else}<Icon name={ic} size={15} class={cls} />{/if}
    <span class="w" class:fx={!!wh} data-tip={u?.raw}>
      {#if r.reads && wh}
        <span class="vb">{WQ.readN(r.reads.length)}{' '}</span>{@render obj(s, wh, wo, WQ.readN(r.reads.length))}
      {:else if change}
        <button class="sdt k" data-sd={s.id} aria-expanded={open} aria-label={open ? WSO.hideChange(s.path ?? '') : WSO.showChange(s.path ?? '')} onclick={() => toggle(s, open)}>{@render words(w)}<Icon name="chevron-right" size={13} class="sdc" /></button>{@render counts(s)}
      {:else if thought}
        <!-- Round 17 (lane compose, Sam's 21): "Thought it through" opens to the whole thinking under it. -->
        <button class="sdt thb k" data-th={s.id} aria-expanded={thOpen} data-tip={thOpen ? WR17.hideThinking : WR17.showThinking} onclick={() => OPENED.set(okey(s), !thOpen)}>{@render words(w)}<Icon name="chevron-right" size={13} class="sdc" /></button>
      {:else if full}
        <button class="sdt k" aria-expanded={whyOpen} aria-label={whyOpen ? WSL.hideWhy(w.obj ? `${w.verb} ${w.obj}` : w.verb) : WSL.showWhy(w.obj ? `${w.verb} ${w.obj}` : w.verb)} onclick={() => OPENED.set(fk, !whyOpen)}>{@render words(w)}{#if r.reps}{' '}<span class="d">{WSL.times(r.reps, failed)}</span>{/if}<Icon name="chevron-right" size={13} class="sdc" /></button>
      {:else}
        {#if wh}<span class="vb">{wl.verb}{' '}</span>{@render obj(s, wh, wo, wl.verb)}{#if wl.tail}<span class="ft">{' '}{wl.tail}</span>{/if}{:else}{@render words(wl)}{/if}{@render counts(s)}{#if r.reps}{' '}<span class="d">{WSL.times(r.reps, failed)}</span>{/if}
      {/if}
      {#if s.exitCode && failed}{' '}<span class="d">{WQ.exit(s.exitCode)}</span>{/if}
      {#if d && !thought}{' '}<span class="d">{d}</span>{/if}<BoatStepMark threadId={tid} stepId={s.id} />
    </span>
    {#if approved?.has(s) && !r.reps && !r.reads}
      <span role="img" aria-label="Approved" data-tip="Approved" style:color="var(--color-green)"><Icon name="check" size={14}/></span>
    {/if}
    <span class="tm" class:now={s.state === 'running' && live}>{time(s)}</span>
    {#if s.state === 'running' && s.kind === 'run' && lastLine(s)}<span class="tail">{lastLine(s)}</span>{/if}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex (a region that scrolls takes the keyboard's focus to scroll) -->
    {#if thought && thOpen}<div class="thk" role="region" aria-label={w.verb} tabindex="0" transition:foldIn>{#if s.detailEntry}<SavedStep {tid} entry={s.detailEntry} step={s} />{:else}{#each thoughtParas(thinking(s)) as q, k (k)}<p class:tht={q.title}>{q.v}</p>{/each}{/if}</div>{/if}
    {#if why && !whyOpen}<span class="tail why">{why}</span>{/if}
    {#if wh && wo}
      <div class="whl" transition:foldIn>
        <div class="wln" class:mono={wh.mono}>
          {#each wh.lines as l, i (i)}
            {#if image && imageRead(r.reads?.[i] ?? s)}
              <button class="picture-path k" onclick={() => viewImage(l)}>{l}</button>
            {:else}
              <div>{l}</div>
            {/if}
          {/each}
        </div>
        <button class="ib sm k wcp" aria-label={WR26.copyWhole} data-tip={WR26.copyWhole} onclick={() => app.copy(wh.lines.join('\n'))}><Icon name="copy" size={14} /></button>
      </div>
    {/if}
  </div>
  {#if wo && s.kind === 'run' && (s.detailEntry || s.output?.length)}
    <div class="slog" transition:foldIn>
      {#if s.detailEntry}<SavedStep {tid} entry={s.detailEntry} step={s} />
      {:else}{s.output?.join('\n')}{/if}
    </div>
  {/if}
  {#if whyOpen}<div class="slog why" transition:foldIn>{full}</div>{/if}
  {/if}
  <BoatCard threadId={tid} stepId={s.id} />
  {#if failed && failLog && s.output?.length}
    <div class="slog">{#each s.output.slice(-6) as l, i (i)}<div class:bad={bad(l)}>{l || ' '}</div>{/each}</div>
  {/if}
  {@const sub = r.reads ? undefined : tree.kids.get(s.id)}
  {#if sub && depth < 4}
    <div class="sub">{#each sub as c (c.id)}{@render one({ s: c }, depth + 1)}{/each}</div>
  {/if}
{/snippet}

<div class="tl qs">
  {#if cut}
    <button class="e more k" data-hold onclick={() => allKey && OPENED.set(allKey, true)}><Icon name="ellipsis" size={15} /><span class="w">{WQ.earlier(hidden)}</span><span class="tm"></span></button>
  {/if}
  {#each seen as r (r.s.id)}{@render one(r, 0)}{/each}
  {#if tail}
    <div class="e n-ask"><Icon name={tail.icon ?? 'shield-alert'} size={15} class="ask" /><span class="w">{tail.text}</span><span class="tm">{tail.time}</span></div>
  {/if}
</div>

<style>
  /* The list: a grey icon column of 16, the words, and a time column of 56; 27 px a row (32 on a phone), no wider than
     600 px so the times stay near their words. */
  .tl.qs {
    max-width: 600px;
    margin: 6px 0 4px;
  }
  /* No rail (POLISH.md 72 is gone): the icon column sits under the summary's chevron. */
  :global(.wd) .tl.qs {
    margin: 6px 0 4px;
    padding-left: 0;
    border-left: 0;
  }
  .qs .e {
    display: grid;
    grid-template-columns: 16px minmax(0, 1fr) 56px;
    column-gap: 10px;
    row-gap: 0;
    align-items: center;
    min-height: 27px;
    padding: 0;
    font-size: 13px;
    color: var(--color-tx);
  }
  .qs .picture-key {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    margin-inline: -5px;
    color: var(--color-acc-tx);
    border-radius: var(--radius-pill);
  }
  .qs .picture-key:hover { background: var(--color-acc-pale); }
  .qs .picture-path {
    display: block;
    color: var(--color-acc-tx);
    text-decoration: underline;
    text-underline-offset: 3px;
    text-align: start;
    font: inherit;
    overflow-wrap: anywhere;
    max-width: 100%;
  }
  :global(.ph) .qs .picture-path { min-height: 38px; }
  .qs .e > :global(.ic) {
    width: 15px;
    height: 15px;
    margin: 0;
    color: var(--color-m2);
  }
  /* Round 16, lane mcp: a server's own picture in the icon column, its own colours, square in its 15 px box. */
  .qs .e > img.mcpi {
    object-fit: contain;
    border-radius: 0;
  }
  .qs .e > :global(.ic.bad) {
    color: var(--color-red);
  }
  .qs .e > :global(.ic.ask) {
    color: var(--color-amber);
  }
  .qs .w {
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    overflow-wrap: normal;
  }
  .qs .o {
    color: var(--color-m1);
  }
  .qs .o.mono {
    font-family: var(--font-mono);
    font-size: 12px;
  }
  .qs .d {
    color: var(--color-m2);
    font-size: 12.5px;
    margin-left: 4px;
  }
  .qs .w :global(.ad),
  .qs .w :global(.rm) {
    font-family: var(--font-mono);
    font-size: 11.5px;
    margin-left: 2px;
  }
  .qs .tm {
    color: var(--color-m2);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    text-align: right;
    white-space: nowrap;
  }
  .qs .tm.now {
    color: var(--color-acc-tx);
  }
  .qs .e.live .w {
    font-weight: 500;
  }
  .qs .n-failed .w,
  .qs .n-failed .o,
  .qs .n-failed .d {
    color: var(--color-red);
  }
  /* r17-subagents: a failed tool call names its tool in the usual ink, says "failed" in red, and its reason sits muted
     under it; ToolSearch and the like are bookkeeping, drawn muted. */
  .qs .n-failed.e.says .w,
  .qs .n-failed.e.says .o {
    color: var(--color-tx);
  }
  .qs .n-failed.e.says .o {
    color: var(--color-m1);
  }
  .qs .ft,
  .qs .n-failed.e.says .w .d {
    color: var(--color-red);
  }
  .qs .tail.why {
    font-family: inherit;
    font-size: 12px;
    white-space: nowrap;
  }
  .slog.why {
    color: var(--color-m1);
  }
  .qs .e.quiet .w,
  .qs .e.quiet .o {
    color: var(--color-m2);
    font-weight: 400;
  }
  .tail {
    grid-column: 2 / -1;
    margin: -2px 0 2px;
    font: 400 11.5px/1.4 var(--font-mono);
    color: var(--color-m2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* A failed step's log: its last lines, the failing ones red. */
  .slog {
    max-width: 576px;
    margin: 4px 0 4px 26px;
    padding: 8px 12px;
    border-radius: var(--radius-8);
    max-height: min(42vh, 420px);
    overflow: auto;
    background: var(--color-s1);
    font: 400 12px/1.55 var(--font-mono);
    color: var(--color-m1);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .slog .bad {
    color: var(--color-red);
  }
  /* "Show N earlier steps": a row like the others. */
  .qs .more {
    width: 100%;
    text-align: left;
    color: var(--color-m1);
    border-radius: 6px;
  }
  .qs .more .w {
    font-size: 12.5px;
  }
  .qs .sub {
    margin-left: 7px;
    padding-left: 12px;
    border-left: 1px solid var(--color-rule);
  }
  /* An edit that opens to its change: its words are the key, with a chevron after them. */
  .sdt {
    display: inline;
    text-align: left;
    border-radius: 4px;
    font: inherit;
    color: inherit;
  }
  .sdt:active {
    transform: none;
  }
  .sdt[aria-expanded='true'] {
    background: none;
  }
  .sdt :global(.sdc) {
    margin-left: 4px;
    vertical-align: -2px;
    color: var(--color-m2);
    /* In long hand: Tailwind reads the shorthand's name as its own utility class and adds it (film.mjs refuses it). */
    transition-property: transform;
    transition-duration: 0.15s;
    transition-timing-function: var(--ease-out);
  }
  .sdt[aria-expanded='true'] :global(.sdc) {
    transform: rotate(90deg);
  }
  /* A row whose words open its change wraps rather than cuts them, so the key keeps its whole size to press. */
  .qs .w:has(.sdt) {
    overflow: visible;
    white-space: normal;
    overflow-wrap: anywhere;
  }
  @media (hover: hover) and (pointer: fine) {
    .sdt:hover,
    .qs .more:hover .w {
      text-decoration: underline;
      text-decoration-color: var(--color-ctl);
      text-underline-offset: 3px;
    }
  }
  /* Round 26 (item 13): a row with a path, a command or a search lays its words out in a line where the detail gives
     way first, then the object: a path keeps its first folder and its file's name and loses its middle from the start
     ("C:\…\Roaming\Lumen\settings.json"), anything else is cut at its end. */
  .qs .w.fx {
    display: flex;
    align-items: baseline;
    column-gap: 0.3em;
  }
  .qs .w.fx > :global(*) {
    flex: none;
  }
  .qs .w.fx > .ob {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .qs .w.fx > :global(.d) {
    flex: 0 1000 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .qs .ob.pth {
    display: flex;
    align-items: baseline;
  }
  /* Where even the file's name has no room (a phone), the root gives way after the middle: clipped, the middle's
     ellipsis then stands for both ("C:\Us…workspace-profile.json"). */
  .ob .phd {
    flex: 0 100 auto;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
  }
  .ob .pmd {
    flex: 0 1000 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    direction: rtl;
    text-align: left;
  }
  .ob .pmd.pmn {
    min-width: 1.6ch;
  }
  /* The file's name never gives way to its folders: whole, unless it alone is wider than the line. */
  .ob .pbs {
    flex: none;
    max-width: 100%;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* The object as a key: plain words that underline under the pointer, as a change's key does. */
  .obk {
    padding: 0;
    border-radius: var(--radius-4);
    font: inherit;
    text-align: left;
    background: none;
  }
  .qs .obk.mono {
    font-family: var(--font-mono);
  }
  .obk:active {
    transform: none;
  }
  .obk[aria-expanded='true'] {
    background: none;
  }
  /* Round 27 (D1): a finger's key for a path or a cut command takes a tap 44 px tall, its words where they are: room
     above and below it (its padding, given back by its margin), and its line clipped only at its sides. */
  :global(.ph) .qs .w:has(> .obk) {
    overflow: clip visible;
  }
  :global(.ph) .obk {
    --tap: max(0px, calc((44px - 1lh) / 2));
    padding-block: var(--tap);
    margin-block: calc(-1 * var(--tap));
  }
  @media (hover: hover) and (pointer: fine) {
    .obk:hover {
      text-decoration: underline;
      text-decoration-color: var(--color-ctl);
      text-underline-offset: 3px;
    }
  }
  /* Opened: the whole of it under the row, each line its own, and its copy key. */
  .qs .e > .whl {
    grid-column: 2 / -1;
    display: flex;
    align-items: flex-start;
    gap: 8px;
    margin: 2px 0 6px;
    padding: 6px 6px 6px 10px;
    border-radius: var(--radius-8);
    background: var(--color-s1);
  }
  .whl .wln {
    flex: 1;
    min-width: 0;
    font-size: 12.5px;
    line-height: 1.5;
    color: var(--color-tx);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
  }
  .whl .wln.mono {
    font-family: var(--font-mono);
    font-size: 12px;
  }
  .whl .wcp {
    flex: none;
    color: var(--color-m1);
  }
  .sdiw {
    display: flow-root;
  }
  /* A phone: 32 px a row and 14 px words, the whole width. */
  :global(.ph) .tl.qs {
    max-width: none;
  }
  :global(.ph) .qs .e {
    min-height: 32px;
    font-size: 14px;
  }
  :global(.ph) .qs .o.mono {
    font-size: 12.5px;
  }
  :global(.ph) .slog {
    margin-left: 0;
    font-size: 11.5px;
  }
  /* A finger's hit area: the words' line is at least 44 px tall to touch (UI-RULES 1.11). */
  :global(.ph) .sdt {
    position: relative;
  }
  :global(.ph) .sdt::after {
    content: '';
    position: absolute;
    inset: -12px -6px;
  }
</style>

<script lang="ts">
  // A file's text in colour (the app's own highlighter, code/highlight.ts), with its line numbers. Only the lines in
  // view are drawn and coloured; what a line leaves open (a block comment, a long string) is carried to the next, worked
  // out once up to the furthest line drawn. A line over 2,000 characters is cut and says so.
  import { palette } from '../../theme/palette.svelte';
  const colors = $derived(palette.current?.editor);
  import Win from './Win.svelte';
  import { syn } from '../../code/syn.svelte';
  import type { Open, Tok } from '../../code/highlight';
  import { WF } from './words-files';
  import { fs } from './open.svelte';

  let { text, path, scroller }: { text: string; path: string; scroller: HTMLElement | undefined } = $props();
  const CUT = 2000;
  const lines = $derived(text.replace(/\r\n?/g, '\n').replace(/\n$/, '').split('\n'));
  const longest = $derived(lines.reduce((m, l) => Math.max(m, Math.min(l.length, CUT)), 0));
  const gutter = $derived(Math.max(3, String(lines.length).length));
  $effect(() => {
    if (!syn.h) void syn.load();
  });
  const lang = $derived(syn.h ? syn.h.langOf(path) : null);
  // Round 16 (ghlinks): opened at a line (a path in a reply, `src/app.ts:42`): scrolled to it, a third down, and
  // marked until another file opens.
  let mark = $state(0);
  $effect(() => {
    const at = fs.at;
    if (!at || at.path !== path || !scroller || !lines.length) return;
    const n = Math.min(at.line, lines.length);
    mark = n;
    fs.at = null;
    requestAnimationFrame(() => scroller && (scroller.scrollTop = Math.max(0, (n - 1) * 20 - scroller.clientHeight / 3)));
  });
  // What each line begins inside of, filled as far as lines have been drawn.
  let opens: Open[] = [];
  let openFor = '';
  function toks(i: number): Tok[] | null {
    const h = syn.h;
    if (!h || !lang) return null;
    const k = path + '\n' + lines.length + '\n' + lang;
    if (k !== openFor) {
      opens = [null];
      openFor = k;
    }
    for (let j = opens.length - 1; j < i; j++) opens.push(h.tokens(lines[j].slice(0, CUT), lang, opens[j]).open);
    return h.tokens(lines[i].slice(0, CUT), lang, opens[i]).toks;
  }
</script>

<div class="fcode mono" style:color={colors?.foreground} style:background={colors?.background}
  style:--g={colors?.background} style:--color-m2={colors?.com ?? colors?.foreground}
  style:--color-syn-kw={colors?.kw ?? colors?.foreground} style:--color-syn-str={colors?.str ?? colors?.foreground}
  style:--color-syn-type={colors?.type ?? colors?.foreground} style:--color-syn-num={colors?.num ?? colors?.foreground}
  style:--color-syn-call={colors?.call ?? colors?.foreground} style:--code-selection={colors?.selectionBackground} style:--gut="{gutter + 2}ch">
  <Win items={lines} h={20} {scroller} key={(_, i) => i} minWidth="calc({longest}ch + var(--gut) + 32px)" label={WF.lines(lines.length)}>
    {#snippet row(l, i)}
      {@const t = toks(i)}
      <div class="fl" class:fmark={i + 1 === mark}><span class="fn num" aria-hidden="true">{i + 1}</span><code
          >{#if t}{#each t as x, j (j)}{#if x.k}<span class="sy-{x.k}">{x.v}</span>{:else}{x.v}{/if}{/each}{:else}{l.slice(0, CUT)}{/if}{#if l.length > CUT}<span class="fcut" data-tip={WF.cutLine}>…</span>{/if}</code
        ></div>
    {/snippet}
  </Win>
</div>

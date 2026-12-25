<script lang="ts">
  // Round 18 (lane makeit): the font menu's body, the same in the computer's pop-up and the phone's sheet: a find
  // field, then the families by kind (With Lumen first), each row drawn in its own face (faces.svelte.ts: a shipped
  // font at once, a Google family once the engine has it, the app's face meanwhile), the chosen one ticked; "Use “…”
  // anyway" for a family the list doesn't hold. ↑ ↓ move from the field through the rows (compose/nav.ts), Enter picks.
  import { onDestroy } from 'svelte';
  import Icon from '../ui/Icon.svelte';
  import { useApp } from '../state/context';
  import { FONT_KINDS, GOOGLE_FONTS, SHIPPED } from './share';
  import { nearView, rowFace, wantFace } from './faces.svelte';
  import { WSH } from './words';

  let { chosen, what, onpick, touch = false }: { chosen: string; what: string; onpick: (family: string) => void; touch?: boolean } = $props();
  const app = useApp();
  let q = $state('');
  let scroller = $state<HTMLElement | null>(null);

  const groups = $derived.by(() => {
    const t = q.trim().toLowerCase();
    const hit = (f: string) => !t || f.toLowerCase().includes(t);
    const out: { kind: string; label: string; fams: string[] }[] = [{ kind: 'shipped', label: WSH.shipped, fams: SHIPPED.map((f) => f.family).filter(hit) }];
    for (const k of FONT_KINDS) out.push({ kind: k, label: WSH.kinds[k], fams: GOOGLE_FONTS.filter((f) => f.kind === k).map((f) => f.family).filter(hit) });
    return out.filter((g) => g.fams.length);
  });
  const typed = $derived(q.trim());
  const typedOk = $derived(/^[A-Za-z][A-Za-z0-9]*( [A-Za-z0-9]+)*$/.test(typed) && typed.length <= 40);
  const listed = $derived(groups.some((g) => g.fams.some((f) => f.toLowerCase() === typed.toLowerCase())));
  const count = $derived(groups.reduce((n, g) => n + g.fams.length, 0));

  // Rows ask for their face as they come near view (never all at once).
  let io: IntersectionObserver | null = null;
  $effect(() => {
    if (!scroller) return;
    io = nearView(scroller, (f) => wantFace(app, f));
    for (const el of scroller.querySelectorAll<HTMLElement>('[data-fam]')) io?.observe(el);
    return () => {
      io?.disconnect();
      io = null;
    };
  });
  function watch(node: HTMLElement) {
    io?.observe(node);
    return { destroy: () => io?.unobserve(node) };
  }
  onDestroy(() => io?.disconnect());
</script>

<label class="tsh-find" class:touch>
  <Icon name="search" size={touch ? 16 : 14} />
  <input bind:value={q} type="search" placeholder={WSH.findFont} aria-label={WSH.findFont} aria-controls="tsh-fl" spellcheck="false" autocomplete="off" autocapitalize="off" data-mi data-first={touch ? undefined : true} />
</label>
<div class="tsh-fl" id="tsh-fl" class:touch bind:this={scroller} role="radiogroup" aria-label={WSH.fontFor(what)}>
  {#each groups as g (g.kind)}
    <div class="tsh-kind" role="group" aria-label={g.label}>
      <h6 class="pgh">{g.label}</h6>
      {#each g.fams as fam (fam)}
        {@const face = rowFace(fam)}
        <button type="button" class="pi k tsh-fam" class:on={chosen === fam} data-mi data-fam={fam} role="radio" aria-checked={chosen === fam} use:watch onclick={() => onpick(fam)}>
          <span class="tsh-fname ell" style:font-family={face}>{fam}</span>
          <span class="sp"></span>
          {#if chosen === fam}<Icon name="check" size={touch ? 17 : 14} class="tick" />{/if}
        </button>
      {/each}
    </div>
  {/each}
  {#if typed && typedOk && !listed}
    <div class="sepr"></div>
    <button type="button" class="pi k tsh-fam tsh-any" data-mi role="radio" aria-checked="false" onclick={() => onpick(typed)}><span class="ell">{WSH.noFont(typed)}</span></button>
  {:else if !count}
    <p class="mnone">{WSH.noneFound}</p>
  {/if}
</div>

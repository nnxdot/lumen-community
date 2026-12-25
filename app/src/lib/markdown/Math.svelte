<script lang="ts">
  // A formula (THREAD-16), set by the web view as MathML from Lumen's own reading of its TeX (math.ts). The elements
  // are made one by one by name from the reader's objects, with only the names and attributes on its lists, and text
  // as text: nothing a reply writes becomes markup. A formula Lumen cannot read shows as its TeX.
  import { MATHML_ATTRS, MATHML_TAGS, texToMathml, type MNode } from './math';

  let { v, display = false, inline = false }: { v: string; display?: boolean; inline?: boolean } = $props();
  const tree = $derived(texToMathml(v, display));
  const NS = 'http://www.w3.org/1998/Math/MathML';
  function make(n: MNode): Element {
    const e = document.createElementNS(NS, MATHML_TAGS.has(n.tag) ? n.tag : 'mrow');
    for (const [k, val] of Object.entries(n.attrs ?? {})) if (MATHML_ATTRS.has(k)) e.setAttribute(k, val);
    for (const k of n.kids) e.append(typeof k === 'string' ? document.createTextNode(k) : make(k));
    return e;
  }
  function draw(node: HTMLElement, t: MNode) {
    node.replaceChildren(make(t));
    return { update: (u: MNode) => node.replaceChildren(make(u)) };
  }
</script>

{#if !tree}
  {#if inline}<code class="tex">{v}</code>{:else}<pre class="tex"><code>{v}</code></pre>{/if}
{:else}
  <span class="mth" class:disp={display} use:draw={tree}></span>
{/if}

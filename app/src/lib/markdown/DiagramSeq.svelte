<script lang="ts">
  // Round 15, lane visuals (part 5): a Mermaid sequence diagram, read by mermaid-more.ts and drawn here: the
  // participants across the top (a person as a round head), their lifelines, each message an arrow down the page in
  // order with its words over it (a dashed one is an answer), a message to itself a loop, notes as soft cards, and
  // loop, alt, opt and par as frames with their tag. Wider than the card, it scrolls inside itself.
  import type { Seq } from './mermaid-more';
  import { WM } from '../media/words-media';

  let { seq, full = false, touch = false }: { seq: Seq; full?: boolean; touch?: boolean } = $props();
  const d = $derived.by(() => {
    const col = Math.max(touch ? 120 : 150, Math.min(240, Math.max(...seq.actors.map((a) => a.label.length * 7.4 + 36))));
    const x = new Map(seq.actors.map((a, i) => [a.id, col * (i + 0.5) + 8]));
    const width = col * seq.actors.length + 16;
    const HEAD = 40;
    let y = HEAD + 22;
    type Item =
      | { k: 'msg'; x1: number; x2: number; y: number; text: string; dashed: boolean; head: string; self: boolean }
      | { k: 'note'; x: number; w: number; y: number; h: number; text: string }
      | { k: 'frame'; y1: number; y2: number; what: string; text: string; depth: number; splits: { y: number; text: string }[] };
    const items: Item[] = [];
    const open: Extract<Item, { k: 'frame' }>[] = [];
    for (const r of seq.rows) {
      if (r.k === 'msg') {
        const self = r.from === r.to;
        items.push({ k: 'msg', x1: x.get(r.from)!, x2: x.get(r.to)!, y: y + 18, text: r.text, dashed: r.dashed, head: r.head, self });
        y += self ? 58 : 44;
      } else if (r.k === 'note') {
        const xs = r.over.map((id) => x.get(id)!);
        const lo = Math.min(...xs),
          hi = Math.max(...xs);
        const w = r.side === 'over' ? Math.max(col * 0.8, hi - lo + col * 0.6) : col * 0.8;
        const cx = r.side === 'over' ? (lo + hi) / 2 : r.side === 'left' ? lo - col * 0.45 : hi + col * 0.45;
        const lines = Math.max(1, Math.ceil((r.text.length * 7) / (w - 20)));
        const h = 16 + lines * 17;
        items.push({ k: 'note', x: Math.max(4, Math.min(width - w - 4, cx - w / 2)), w, y: y + 4, h, text: r.text });
        y += h + 14;
      } else if (r.k === 'open') {
        const f = { k: 'frame' as const, y1: y, y2: y, what: r.what, text: r.text, depth: open.length, splits: [] };
        open.push(f);
        items.push(f);
        y += 30;
      } else if (r.k === 'else') {
        const f = open[open.length - 1];
        if (f) f.splits.push({ y, text: r.text });
        y += 28;
      } else {
        const f = open.pop();
        if (f) f.y2 = y + 4;
        y += 14;
      }
    }
    const height = y + 16;
    const said = seq.rows.flatMap((r) => (r.k === 'msg' ? [WM.seqWords(seq.actors.find((a) => a.id === r.from)?.label ?? r.from, seq.actors.find((a) => a.id === r.to)?.label ?? r.to, r.text)] : [])).join('. ');
    return { col, x, width, height, HEAD, items, said };
  });
</script>

<div class="vsq" class:full role="img" aria-label="{WM.participants(seq.actors.length)}. {d.said}">
  <div class="vsq-in" style:width="{d.width}px" style:height="{d.height}px">
    <svg width={d.width} height={d.height} viewBox="0 0 {d.width} {d.height}" aria-hidden="true">
      {#each d.items as it, i (i)}
        {#if it.k === 'frame'}
          <rect class="vsq-fr" x={8 + it.depth * 8} y={it.y1} width={d.width - 16 - it.depth * 16} height={Math.max(24, it.y2 - it.y1)} rx="12" />
          {#each it.splits as s, j (j)}<line class="vsq-sp" x1={8 + it.depth * 8} x2={d.width - 8 - it.depth * 8} y1={s.y + 6} y2={s.y + 6} />{/each}
        {/if}
      {/each}
      {#each seq.actors as a (a.id)}<line class="vsq-life" x1={d.x.get(a.id)} x2={d.x.get(a.id)} y1={d.HEAD} y2={d.height - 8} />{/each}
      {#each d.items as it, i (i)}
        {#if it.k === 'msg'}
          {#if it.self}
            <path class="vsq-m" class:dash={it.dashed} d="M{it.x1} {it.y} H{it.x1 + 34} Q{it.x1 + 44} {it.y} {it.x1 + 44} {it.y + 10} V{it.y + 14} Q{it.x1 + 44} {it.y + 24} {it.x1 + 34} {it.y + 24} H{it.x1 + 4}" />
            <path class="vsq-hd" d="M{it.x1 + 1} {it.y + 24} l8 -4.5 v9 z" />
          {:else}
            {@const dir = Math.sign(it.x2 - it.x1)}
            <line class="vsq-m" class:dash={it.dashed} x1={it.x1} x2={it.x2 - dir * 2} y1={it.y} y2={it.y} />
            {#if it.head === 'arrow'}<path class="vsq-hd" d="M{it.x2} {it.y} l{-dir * 9} -4.5 v9 z" />{/if}
            {#if it.head === 'open'}<path class="vsq-op" d="M{it.x2 - dir * 9} {it.y - 5} L{it.x2} {it.y} L{it.x2 - dir * 9} {it.y + 5}" />{/if}
            {#if it.head === 'cross'}<path class="vsq-op" d="M{it.x2 - dir * 10} {it.y - 5} l8 10 M{it.x2 - dir * 10} {it.y + 5} l8 -10" />{/if}
          {/if}
        {/if}
      {/each}
    </svg>
    {#each seq.actors as a (a.id)}
      <span class="vsq-a" class:person={a.person} style:left="{d.x.get(a.id)! - d.col / 2 + 8}px" style:width="{d.col - 16}px">{#if a.person}<i aria-hidden="true"></i>{/if}<span>{a.label}</span></span>
    {/each}
    {#each d.items as it, i (i)}
      {#if it.k === 'msg'}
        <span class="vsq-t" title={it.text} style:left="{it.self ? it.x1 : (it.x1 + it.x2) / 2}px" style:max-width={Math.min(260, it.self ? d.col : Math.abs(it.x1 - it.x2) + d.col - 8) + 'px'} style:top="{it.y - 20}px">{it.text}</span>
      {:else if it.k === 'note'}
        <span class="vsq-n" style:left="{it.x}px" style:top="{it.y}px" style:width="{it.w}px" title={it.text} style:height="{it.h}px">{it.text}</span>
      {:else if it.k === 'frame'}
        <span class="vsq-tag" style:left="{14 + it.depth * 8}px" style:top="{it.y1 + 6}px"><b>{it.what}</b>{#if it.text} {it.text}{/if}</span>
        {#each it.splits as s, j (j)}{#if s.text}<span class="vsq-tag else" style:left="{14 + it.depth * 8}px" style:top="{s.y + 10}px">{s.text}</span>{/if}{/each}
      {/if}
    {/each}
  </div>
</div>

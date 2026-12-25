<script lang="ts">
  // A small picture of the card a computer shows when it pairs a phone (polish10-phone p6), so a new person knows
  // what to look for. A sketch: the card's two lines and a code-like square that is drawn, not a real code, so a
  // camera pointed at this picture reads nothing.
  import { WR } from '../words-reach';

  // A fixed 21-by-21 pattern: the three corner squares of a code, and between them cells from a small hash.
  const N = 21;
  const corner = (r: number, c: number) => {
    const f = (a: number, b: number) => a >= 0 && a < 7 && b >= 0 && b < 7 && (a === 0 || a === 6 || b === 0 || b === 6 || (a >= 2 && a <= 4 && b >= 2 && b <= 4));
    const near = (a: number, b: number) => a >= -1 && a <= 7 && b >= -1 && b <= 7;
    if (f(r, c) || f(r, c - (N - 7)) || f(r - (N - 7), c)) return 1;
    if (near(r, c) || near(r, c - (N - 7)) || near(r - (N - 7), c)) return 0;
    return -1;
  };
  let d = '';
  for (let r = 0; r < N; r++)
    for (let c = 0; c < N; c++) {
      const k = corner(r, c);
      const on = k === -1 ? ((r * 7 + c * 13 + ((r * c) % 5)) * 2654435761) % 7 < 3 : k === 1;
      if (on) d += `M${c} ${r}h1v1h-1z`;
    }
</script>

<figure class="cardpic" aria-hidden="true">
  <div class="scr">
    <span class="cw"><b>{WR.cardTitle}</b><small>{WR.cardText}</small></span>
    <svg class="code" viewBox="-1 -1 {N + 2} {N + 2}" width="84" height="84" shape-rendering="crispEdges"><rect x="-1" y="-1" width={N + 2} height={N + 2} class="plate" /><path {d} class="mods" /></svg>
  </div>
  <div class="base"></div>
  <figcaption>{WR.cardCaption}</figcaption>
</figure>

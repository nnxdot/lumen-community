<script lang="ts">
  // A QR picture of the pairing link, drawn as plain squares in one SVG path (qrcode-generator 2.0.4, MIT, loaded
  // only with the Devices screen). Ink on white with a four-module quiet zone, so any camera reads it.
  import qrcode from 'qrcode-generator';

  let { text, label }: { text: string; label: string } = $props();
  const CELL = 4;
  const QUIET = 4;
  const drawn = $derived.by(() => {
    const q = qrcode(0, 'M');
    q.addData(text, 'Byte');
    q.make();
    const n = q.getModuleCount();
    let d = '';
    for (let r = 0; r < n; r++) {
      let c = 0;
      while (c < n) {
        if (!q.isDark(r, c)) {
          c++;
          continue;
        }
        const start = c;
        while (c < n && q.isDark(r, c)) c++;
        d += `M${start + QUIET} ${r + QUIET}h${c - start}v1h-${c - start}z`;
      }
    }
    return { d, size: n + QUIET * 2 };
  });
</script>

<svg class="qr" role="img" aria-label={label} viewBox="0 0 {drawn.size} {drawn.size}" width={drawn.size * CELL} height={drawn.size * CELL} shape-rendering="crispEdges">
  <rect width={drawn.size} height={drawn.size} fill="#fff" />
  <path d={drawn.d} fill="#1c1c1b" />
</svg>

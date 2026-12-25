<script module lang="ts">
  import glyph from '../../../tools/mark/echo.svg?raw';

  // Only the bundled artwork. Keep the brand dot intact and let the theme color the two L strokes.
  const outline = glyph.match(/<path[^>]* d="([^"]+)"/)![1];
  const [, cx, cy, radius, dot] = glyph.match(/<circle cx="([^"]+)" cy="([^"]+)" r="([^"]+)" fill="([^"]+)"/)!;
</script>

<script lang="ts">
  let { size = 24, class: cls = '' }: { size?: number; class?: string } = $props();
</script>

<svg class="lmark {cls}" width={size} height={size} viewBox="176 176 672 672" aria-hidden="true" focusable="false">
  <path fill="var(--color-mark)" fill-rule="evenodd" d={outline} />
  <circle {cx} {cy} r={radius} fill={dot} />
</svg>

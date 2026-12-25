<script lang="ts">
  // A path on one line: the folders give way first, the file's name stays whole (a path differs at its end). Round 26
  // (item 13): a Windows path's folders too.
  let { path }: { path: string } = $props();
  const cut = $derived.by(() => {
    const i = Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\'));
    return i <= 0 ? ['', path] : [path.slice(0, i + 1), path.slice(i + 1)];
  });
</script>

<span class="path mono" title={path}><span class="dir">{cut[0]}</span><span class="base">{cut[1]}</span></span>

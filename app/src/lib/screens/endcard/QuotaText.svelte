<script lang="ts">
  // Round 28 (item 118): the agent's own words on its limit, its links pressable (opened by the system, as a reply's
  // links are).
  import { getShell, knownShell } from '../../shell/index';
  import { linkParts } from './quota';

  let { text, cls = '' }: { text: string; cls?: string } = $props();
  const parts = $derived(linkParts(text));
  function open(ev: MouseEvent, url: string) {
    ev.preventDefault();
    const s = knownShell;
    if (s) void s.openLink(url);
    else void getShell().then((x) => x.openLink(url));
  }
</script>

<span class="ecq bidi {cls}">{#each parts as p, i (i)}{#if p.url}<a class="eclk" href={p.url} target="_blank" rel="noreferrer" onclick={(ev) => open(ev, p.url ?? '')}>{p.text}</a>{:else}{p.text}{/if}{/each}</span>

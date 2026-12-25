<script lang="ts">
  // What's New (SHELL-42; Lumen's WhatsNewSheet): what has come to Lumen Next lately, as numbered lines, each with its
  // icon, a title and one sentence, then Continue. Shown once per edition after an update (start-r9.svelte.ts), and
  // from About and the command menu. Closing it marks this edition seen.
  import './icons-r9';
  import './r9.css';
  import Icon from '../../ui/Icon.svelte';
  import R9Sheet from './R9Sheet.svelte';
  import { W9, WHATS_NEW } from './words-r9';
  import { markWhatsNewSeen, r9 } from './r9-state.svelte';

  function done() {
    markWhatsNewSeen();
    r9.whatsNew = false;
  }
</script>

<R9Sheet title={W9.newTitle} onClose={done} wide cls="r9new">
  <ol class="newlist">
    {#each WHATS_NEW as it, i (it.title)}
      <li>
        <span class="wnn num" aria-hidden="true">{String(i + 1).padStart(2, '0')}</span>
        <span class="wni" aria-hidden="true"><Icon name={it.icon} size={16} /></span>
        <span class="wnt"><b>{it.title}</b><span>{it.text}</span></span>
      </li>
    {/each}
  </ol>
  <div class="row wnk"><button class="btn pri k" onclick={done}>{W9.newContinue}</button></div>
</R9Sheet>

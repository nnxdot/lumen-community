<script lang="ts">
  // The first open, in the list (polish10-computer p8): the list stays quiet until there is a thread, and says what
  // will show here. The one guide is beside it (FirstAgents: the detail, a Fold's right page); on a phone the guide
  // is the list itself, so nothing is said here twice.
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { WR } from '../../words-reach';

  const app = useApp();
</script>

{#if app.layout !== 'phone' && !app.all.length}
  <div class="zero fquiet">
    <span class="zi" aria-hidden="true"><Icon name="inbox" size={20} /></span>
    <b>{WR.listEmpty[0]}</b><span>{WR.listEmpty[1]}</span>
  </div>
{/if}

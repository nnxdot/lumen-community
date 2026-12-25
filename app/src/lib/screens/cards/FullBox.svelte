<script lang="ts">
  // THREAD-07: the box "More ways to allow" opens: what Full access means, and Allow everything as a held key.
  // Its own file so the held key and its answer load when the box first opens (lane fix: the first script's cap).
  import { useApp } from '../../state/context';
  import type { RequestPending } from '../../protocol/types';
  import HoldKey from './HoldKey.svelte';
  import { allowAll } from '../../state/cards-req.svelte';
  import { WKR as WK } from '../../words-cards-req';

  let { id, pd, label, onAll }: { id: string; pd: RequestPending; label: string; onAll?: () => unknown } = $props();
  const app = useApp();
</script>

<div class="fullbox">
  <p>{WK.fullLine}</p>
  <HoldKey {label} tip={WK.approveFullTip} cls="danger" onDone={() => (onAll ? onAll() : allowAll(app, id, pd))} />
</div>

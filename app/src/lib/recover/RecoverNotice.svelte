<script lang="ts">
  // Round 16 (recover): the notice a part shows in its own place when it couldn't be drawn (Recover.svelte draws it).
  // Lane join: its own module, loaded when a part first fails, so a computer's first script carries only the boundary.
  import Icon from '../ui/Icon.svelte';
  import { WRC } from './words-recover';

  let { name, error, reset, small = false }: { name: string; error: unknown; reset: () => void; small?: boolean } = $props();
  let copied = $state(false);

  const why = (e: unknown) => String((e as Error)?.message ?? e).split('\n')[0].slice(0, 200) || 'an error with no words';
  function copy(e: unknown) {
    const stack = String((e as Error)?.stack ?? '').split('\n').slice(1, 6).map((l) => l.trim()).join('\n');
    void navigator.clipboard?.writeText(`${name}: ${why(e)}\n${stack}`).then(() => (copied = true), () => {});
  }
</script>

<div class="rcv" class:small role="alert" data-part={name}>
  <Icon name="circle-alert" size={small ? 15 : 18} />
  <span class="rcvt"><b>{WRC.partFailed}</b>{#if !small}<span>{WRC.partFailedText}</span>{/if}</span>
  <span class="rcvk">
    <button class="btn out k" onclick={() => ((copied = false), reset())}><Icon name="refresh-cw" size={14} />{WRC.tryAgain}</button>
    <button class="lk k" onclick={() => copy(error)}><Icon name="copy" size={14} />{copied ? WRC.copied : WRC.copyDetails}</button>
  </span>
</div>

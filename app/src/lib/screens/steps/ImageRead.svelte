<script lang="ts">
  import { untrack } from 'svelte';
  import type { Step } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import { scrollerOf } from '../../media/near';
  import { fold } from './fold';
  import { previewMs } from './image-read';

  let { step, thread, live, recent }: { step: Step; thread: string; live: boolean; recent: string[] } = $props();
  const app = useApp();
  let near = $state(false);
  let expired = $state(false);
  let ready = $state(false);
  const path = $derived(step.path);
  const running = $derived(live && step.state === 'running');
  // Don't fetch a historical image on remount. A newly received picture gets
  // its full display time after loading, even across a slower connection.
  const isFresh = () => running || (step.state === 'ok' && step.startedAt + (step.ms ?? 0) + previewMs > Date.now());
  const fresh = $derived(isFresh());
  function observe(node: HTMLElement) {
    const io = new IntersectionObserver(entries => {
      near = entries.some(e => e.isIntersecting);
    }, { root: scrollerOf(node), rootMargin: '120px' });
    io.observe(node);
    return { destroy: () => io.disconnect() };
  }
  async function load(src: string, signal: AbortSignal) {
    const [{ streamPicture }, { default: Pic }, { openStream }] = await Promise.all([
      import('../../media/files'), import('../../media/Pic.svelte'), import('../../media/stream-view'),
    ]);
    const given = await streamPicture(app, thread, src, signal, true);
    if (!signal.aborted) ready = true;
    return { Pic, given, openStream };
  }
  let request = $state.raw<ReturnType<typeof load>>();
  $effect(() => {
    if (!near || !path || expired || !fresh) return;
    // An off-screen step may have aged while the observer was asleep.
    if (!untrack(isFresh)) { expired = true; return; }
    const controller = new AbortController();
    request = load(path, controller.signal);
    // A stalled transfer or read never keeps the preview alive indefinitely.
    const max = setTimeout(() => expired = true, 30_000);
    return () => {
      clearTimeout(max);
      controller.abort();
      request = undefined;
      ready = false;
    };
  });
  $effect(() => {
    if (running || !ready) return;
    const timer = setTimeout(() => expired = true, previewMs);
    return () => clearTimeout(timer);
  });
</script>

{#if !expired && fresh && path && thread && !app.guest && app.has('reply-files')}
  <div use:observe class="picture-anchor">
    {#if request}
      {#await request then picture}
        {@const Pic = picture.Pic}
        <div class="step-picture" transition:fold>
          <Pic src={path} {thread} given={picture.given} open={() => picture.openStream(app, thread, path!, recent, picture.given)} />
        </div>
      {:catch}
        <!-- A missing or oversized file leaves the original step intact. -->
      {/await}
    {/if}
  </div>
{/if}

<style>
  .step-picture { width: min(260px, 100%); margin-block: 6px; }
  .step-picture :global(.rpic), .step-picture :global(img) { max-height: 156px; object-fit: contain; }
</style>

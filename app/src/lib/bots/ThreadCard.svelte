<script lang="ts">
  // One of the person's threads a bot spoke of, as a card under its answer (round 9's drawing): the state as a tinted
  // icon, the title, the agent and the state in words, how long ago, and a press opens it. A thread since deleted
  // says so and opens nothing.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { age } from '../time';
  import { W, dot } from '../words';
  import { openFromBots } from './open';
  import { WBU } from './words-botsui';

  let { id }: { id: string } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const kind = $derived.by(() => {
    if (!s) return 'gone';
    if (s.done) return 'done';
    const k = s.attention.kind;
    if (k === 'request' || k === 'question' || k === 'failure' || k === 'review' || k === 'working' || k === 'finished') return k;
    return s.run === 'working' ? 'working' : 'idle';
  });
  const ICON: Record<string, string> = { request: 'shield-alert', question: 'message-square', failure: 'circle-x', review: 'git-pull-request', working: 'loader-circle', finished: 'circle-check', done: 'circle-check', idle: 'message-square-text', gone: 'circle-dashed' };
  const line = $derived(s ? dot(app.agentName(s.agentId), WBU.state[kind]) : WBU.threadGone);
</script>

{#if s}
  <button class="tcard k" aria-label={WBU.openThread(s.title || W.untitled)} onclick={() => openFromBots(app, id)}>
    <span class="tci k-{kind}"><Icon name={ICON[kind]} size={15} /></span>
    <span class="tct"><b class="ell bidi" class:unt={!s.title}>{s.title || W.untitled}</b><span class="ell">{line}</span></span>
    <time class="tca">{age(s.attention.at, app.minute)}</time>
    <Icon name="chevron-right" size={14} class="tcc" />
  </button>
{:else}
  <div class="tcard gone"><span class="tci k-gone"><Icon name={ICON.gone} size={15} /></span><span class="tct"><span>{line}</span></span></div>
{/if}

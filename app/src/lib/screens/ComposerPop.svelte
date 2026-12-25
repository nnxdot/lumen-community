<script lang="ts" module>
  export interface PopItem {
    key: string;
    label: string;
    detail?: string;
    kind: 'file' | 'cmd' | 'lumen' | 'prompt' | 'bot' | 'thread' | 'model' | 'project';
  }
</script>

<script lang="ts">
  // The list above the composer while "@" or "/" is typed: the folder's files, or the thread's commands and the
  // saved prompts. The caret stays in the composer; ↑ ↓ move, Enter or Tab puts the item in, Esc closes. A finger
  // taps a row.
  import BotFace from '../bots/BotFace.svelte';
  import { bots } from '../bots/bots.svelte';
  import { useApp } from '../state/context';
  const app = useApp();
  import Icon from '../ui/Icon.svelte';
  import { optionId } from './thread/poprefs';
  import { fileHints } from './thread/poprefs';
  import { WW } from '../words-work';
  import { WMN } from '../newthread/words-mentions';

  let { items, at, kind, onPick, onHover, project, keyboard = false, base = 'cpop' }: { project?: string; keyboard?: boolean; items: PopItem[]; at: number; kind: '@' | '/'; onPick: (it: PopItem) => void; onHover: (i: number) => void; base?: string } = $props();
  const hints = $derived(fileHints(items));
  let list: HTMLDivElement | undefined = $state();
  $effect(() => {
    // The highlighted row stays in view as the arrows move it. Round 27 (87): the list alone scrolls; scrollIntoView
    // moved every scroller around it too, the page and the thread behind the message box.
    void at;
    const l = list;
    const r = l?.querySelector<HTMLElement>(`[data-i="${at}"]`);
    if (!l || !r) return;
    if (r.offsetTop < l.scrollTop) l.scrollTop = r.offsetTop;
    else if (r.offsetTop + r.offsetHeight > l.scrollTop + l.clientHeight) l.scrollTop = r.offsetTop + r.offsetHeight - l.clientHeight;
  });
  const icon = (it: PopItem) => (it.kind === 'file' ? 'file' : it.kind === 'prompt' ? 'message-square-text' : it.kind === 'lumen' ? 'zap' : it.kind === 'bot' ? 'bot' : it.kind === 'thread' ? 'message-square-text' : it.kind === 'model' ? 'users' : it.kind === 'project' ? 'folder' : 'terminal');
  // r20-mentions: under "@", a heading where the kind changes (Threads, Bots, Models, Projects, Files), when the
  // engine takes models and projects (before it, the list is as it was: one kind after another, unheaded).
  const AT_HEAD: Partial<Record<PopItem['kind'], string>> = { thread: WMN.threads, bot: WMN.bots, model: WMN.models, project: WMN.projects, file: WMN.files };
  const grouped = $derived(kind === '@' && items.some((x) => x.kind === 'model' || x.kind === 'project'));
  // Round 26 (lane composer, Sam's 43: "phone shows mentions but wont let me select cuz it closes the picker"): a
  // finger's tap takes the row the moment the finger lifts, and calls off the tap's own focus change and click. Until
  // now the row waited for the tap's click, which comes last, after the web view has handled the tap: anything that
  // happens first on a phone (the field losing the focus, which closes the list 150 ms later in Composer.svelte;
  // Android putting the keyboard away, after which phone-root.ts lets go of the field; the page growing by the
  // keyboard's height; the list filled again as files arrive) left the click nothing to land on. A finger that moved
  // (the list scrolled) takes nothing; a mouse takes the row by its click, as before.
  let touch: { x: number; y: number; key: string } | null = null;
  function touchStart(e: TouchEvent, key: string) {
    const t = e.touches[0];
    touch = e.touches.length === 1 && t ? { x: t.clientX, y: t.clientY, key } : null;
  }
  function touchMove(e: TouchEvent) {
    const t = e.touches[0];
    if (touch && t && Math.hypot(t.clientX - touch.x, t.clientY - touch.y) > 8) touch = null;
  }
  function touchEnd(e: TouchEvent, it: PopItem) {
    const was = touch;
    touch = null;
    if (!was || was.key !== it.key || !e.cancelable) return;
    e.preventDefault();
    onPick(it);
  }
</script>

<div class="cpop" class:files-in={kind === '@'} id={base} role="listbox" aria-label={kind === '@' ? WW.files : WW.commands} bind:this={list}>
  {#each items as it, i (it.key)}
    {#if kind === '/' && (i === 0 || (items[i - 1].kind === 'prompt') !== (it.kind === 'prompt'))}
      <div class="mh" role="presentation">{it.kind === 'prompt' ? WW.prompts : WW.commands}</div>
    {:else if (grouped || (project && it.kind === 'file')) && (i === 0 || items[i - 1].kind !== it.kind)}
      <div class="mh ell" role="presentation">{AT_HEAD[it.kind]}{#if project && it.kind === 'file'} · {project}{/if}</div>
    {/if}
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <div class="pi" class:model-choice={it.kind === 'model'} id={optionId(base, i, it)} data-i={i} role="option" aria-selected={i === at} class:on={i === at} tabindex="-1" onpointerdown={(e) => e.preventDefault()} ontouchstart={(e) => touchStart(e, it.key)} ontouchmove={touchMove} ontouchend={(e) => touchEnd(e, it)} ontouchcancel={() => (touch = null)} onclick={() => onPick(it)} onpointermove={() => i !== at && onHover(i)}>
      {#if it.kind === 'bot' && bots(app).find(it.key.slice(2))}
        <BotFace bot={bots(app).find(it.key.slice(2))!} size="mini" />
      {:else}
        <Icon name={icon(it)} size={15} />
      {/if}
      {#if it.kind === 'file'}{@const h = hints.get(it.label)}
        <span class="cl mono" title={it.label} aria-label={it.label}><bdi>{h?.name ?? it.label}</bdi>{#if h?.parent}<span class="hint-dir"> · <bdi>{h.parent}</bdi></span>{/if}</span>{:else}<span class="cl bidi" class:mono={it.kind !== 'prompt' && it.kind !== 'thread' && it.kind !== 'model' && it.kind !== 'project'}>{it.label}</span>{/if}
      {#if it.detail}<span class="cd">{it.detail}</span>{/if}
      {#if keyboard && i === at}<span class="mq" aria-hidden="true">↵</span>{/if}
    </div>
  {:else}
    <div class="mnone">{kind === '@' ? WW.noFiles : WW.noCommands}</div>
  {/each}
</div>

<style>
  .hint-dir { color: var(--color-m2); }
</style>

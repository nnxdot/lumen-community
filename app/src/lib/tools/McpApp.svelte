<script lang="ts">
  import type { McpAppCard, McpAppsReply } from '../protocol/types';
  import { knownShell } from '../shell/index';
  import { useApp } from '../state/context';
  import { look } from '../look.svelte';
  import { currentVariables, followAppTheme } from './app-theme';
  import { pacer } from '../markdown/card-pace';
  import { readCall, validId, context, handshake, type Call } from './app-rpc';

  let { card, threadId }: { card: McpAppCard; threadId: string } = $props();
  const app = useApp();
  const origin = knownShell?.cardOrigin?.();
  let frame = $state<HTMLIFrameElement>();
  let content = $state.raw<McpAppsReply>();
  let pending = $state.raw<Call>();
  let sent = false;
  let initialized = false;
  let active = $state(false);
  let busy = $state(false);
  let error = $state('');
  let height = $state(240);
  let generation = 0;
  const title = $derived(`${card.server} · ${card.tool}`);
  const post = (msg: unknown) => frame?.contentWindow?.postMessage(msg, '*');
  const deny = (id: Call['id'], message: string) => post({ jsonrpc: '2.0', id, error: { code: -32000, message } });
  const notify = (topic: string, params: unknown) => post({ jsonrpc: '2.0', method: 'ui/notifications/' + topic, params });
  $effect(() => {
    const f = frame;
    if (!f) return;
    const hand = pacer().add(f, m => f.contentWindow?.postMessage(m, '*'), false);
    return () => hand.drop();
  });
  $effect(() => {
    if (!active) return;
    let previous = '';
    const publish = () => {
      const next = context(look.dark, !!app.client, currentVariables());
      const key = JSON.stringify(next);
      if (key === previous) return;
      previous = key;
      notify('host-context-changed', next);
    };
    publish();
    return followAppTheme(publish);
  });
  function close() {
    generation++;
    sent = initialized = active = busy = false;
    content = pending = undefined;
  }
  async function open() {
    error = '';
    busy = true;
    const current = ++generation;
    try {
      const r = await app.engine.call('mcp.apps', { threadId, id: card.id });
      if (!r.html || !r.input || !r.result) throw Error();
      if (generation === current) content = r;
    } catch { error = 'This app is no longer available.'; }
    finally { if (generation === current) busy = false; }
  }
  function heard(e: MessageEvent) {
    if (!frame?.contentWindow || e.source !== frame.contentWindow || e.origin !== 'null' || !content) return;
    const m = e.data;
    if (!sent && m?.lumenCardReady === true) {
      sent = true;
      post({ lumenCard: content.html, mcpStyles: currentVariables(), theme: look.dark ? 'dark' : 'light' });
      return;
    }
    if (!sent || m?.jsonrpc !== '2.0') return;
    if (m.method === 'ui/initialize' && !initialized && validId(m.id)) {
      initialized = true;
      post({ jsonrpc: '2.0', id: m.id, result: handshake(look.dark, !!app.client, currentVariables()) });
    } else if (m.method === 'ui/notifications/initialized' && initialized && !active) {
      active = true;
      notify('tool-input', { arguments: JSON.parse(content.input!) });
      notify('tool-result', JSON.parse(content.result!));
    } else if (m.method === 'ui/notifications/size-changed' && Number.isFinite(m.params?.height)) {
      height = Math.min(600, Math.max(120, Math.round(m.params.height)));
    } else if (validId(m.id)) {
      const call = readCall(m);
      if (!call || !active || busy || pending) deny(m.id, 'Unavailable or awaiting approval');
      else pending = call;
    }
  }
  async function answer(allow: boolean) {
    if (!pending || busy) return;
    const { id, tool, args } = pending;
    pending = undefined;
    if (!allow) return deny(id, 'Declined');
    busy = true;
    const current = generation;
    try {
      const r = await app.engine.call('mcp.apps', { threadId, id: card.id, tool, arguments: args });
      if (current === generation) post({ jsonrpc: '2.0', id, result: JSON.parse(r.result!) });
    } catch { if (current === generation) deny(id, 'This call failed or is no longer allowed'); }
    finally { if (current === generation) busy = false; }
  }
</script>

<svelte:window onmessage={heard} />
<section aria-label={title}>
  <div class="top"><strong>{title}</strong>
    {#if content}<button class="btn out k" onclick={close}>Close app</button>
    {:else if origin}<button class="btn out k" disabled={busy} onclick={open}>Open app</button>{/if}
  </div>
  <small>{error || (origin ? 'Sandboxed app · Each tool call needs your approval.' : 'Open in the Lumen app to interact.')}</small>
  {#if content && origin}
    <iframe bind:this={frame} {title} src="{origin}/card" sandbox="allow-scripts" referrerpolicy="no-referrer" allow="" style:height="{height}px"></iframe>
    {#if pending}
      <div role="group" aria-label="Review app request">
        Allow {card.server} to run <b>{pending.tool}</b> with these arguments?
        <pre>{pending.args}</pre>
        <button class="btn out k" onclick={() => answer(false)}>Deny</button>
        <button class="btn pri k" onclick={() => answer(true)}>Allow once</button>
      </div>
    {/if}
  {/if}
</section>

<style>
  section { min-width: 0; color: var(--color-tx); border: 1px solid var(--color-line); background: var(--color-s1); border-radius: var(--radius-8); padding: 12px; margin-block: 8px; overflow-wrap: anywhere; }
  .top { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; justify-content: space-between; }
  small { color: var(--color-m1); font-size: 12px; }
  iframe { width: 100%; border: 0; display: block; margin-top: 8px; }
  pre { white-space: pre-wrap; font-family: var(--font-mono); max-height: 240px; overflow: auto; }
  @media (pointer: coarse) { button { min-height: 44px; } }
</style>

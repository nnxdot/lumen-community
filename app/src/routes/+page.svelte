<script module lang="ts">
  // Set by the build (vite.config.ts): true in the Tauri app's own build.
  declare const __LUMEN_TAURI__: boolean;
</script>

<script lang="ts">
  // The page: asks the shell what this app is, then runs one App on one engine. A computer (a host) has its own
  // engine. A phone (a client) runs the computer's once paired, the demo's when asked, and the Connect screen
  // until then (REMOTE.md).
  import '../app.css';
  import { pickEngine, type Picked } from '../lib/engine';
  import { App } from '../lib/state/app.svelte';
  import { getShell } from '../lib/shell/index';
  import type { Shell } from '../lib/shell/types';
  import { Connect } from '../lib/state/lazy.svelte';
  import Host from '../lib/Host.svelte';
  import Recover from '../lib/recover/Recover.svelte';
  import { sweepStored } from '../lib/recover/stored';
  import { installGuard } from '../lib/guard';

  const search = new URLSearchParams(location.search);
  type Run = { app: App; picked: Picked; n: number };
  let shell = $state.raw<Shell | null>(null);
  let run = $state.raw<Run | null>(null);
  let connect = $state.raw<{ note?: string } | null>(null);
  // NOTIFY.md, "Links": a pairing link opened while this phone has no computer goes to the Connect screen.
  let offered = $state<string | undefined>(undefined);
  $effect(() => {
    if (!shell || !connect) return;
    return shell.onOpen((_t, more) => {
      if (more?.place === 'pair' && more.link) offered = more.link;
    });
  });
  // Round 9 (THREAD-47, PLATFORM-09): a thread or a side chat in a window of its own, `?window=…` (own-window.ts).
  let own = $state.raw<import('../lib/screens/side/own-window').Own | null>(null);
  let n = 0;

  function start(picked: Picked, client: boolean, machineName?: string, demo = false) {
    run = { app: new App(picked.engine, search, { client, demo, ...(machineName ? { machineName } : {}) }), picked, n: ++n };
    connect = null;
  }
  async function boot() {
    if (search.get('window')) return void import('../lib/screens/side/own-window').then(async (m) => (own = await m.ownWindow(search)));
    const s = await getShell(search);
    shell = s;
    const info = await s.info();
    if (info.kind === 'host') return start(pickEngine(search), false);
    if (info.paired) return start(pickEngine(search), true, info.paired.machineName);
    showConnect();
  }
  function showConnect(note?: string) {
    run = null;
    connect = note ? { note } : {};
    void Connect.get();
  }
  /** The Connect screen paired this phone, or asked for the demo. */
  async function connected(how: { machineName: string } | 'demo') {
    if (how === 'demo') {
      const { demoMock } = await import('../lib/engine/mock/load');
      const mock = demoMock();
      mock.isDemo = true;
      return start({ engine: mock, mock, data: 'demo' }, true, mock.machineName, true);
    }
    start(pickEngine(search), true, how.machineName);
  }
  /** A running app is left: forgotten, removed by the computer, or the demo closed. */
  function leave(why: 'forgot' | 'removed' | 'unpaired' | 'demo', note?: string) {
    showConnect(note ?? (why === 'removed' ? 'removed' : undefined));
  }
  // Round 16 (recover): what this device keeps that can't be read is reset, that key alone, before anything reads it.
  sweepStored();
  // The web view's own menu, drags and keys, kept off the app's chrome from the first paint (guard.ts).
  installGuard();
  void boot();
  // For the checkers (checks/lib.mjs, fresh): the app again as it opens, with a new shell, engine and App, without
  // loading the page again. Not in the app's own build.
  if (!(typeof __LUMEN_TAURI__ !== 'undefined' && __LUMEN_TAURI__))
    (window as unknown as { __lumenRestart?: () => Promise<void> }).__lumenRestart = async () => {
      run = null;
      connect = null;
      await Promise.resolve();
      await boot();
    };
</script>

{#if own}
  <own.C {...own.props} />
{:else if run}
  {#key run.n}
    <!-- Round 16 (recover): the last boundary: the parts have their own, and this one keeps the page from going dead. -->
    <Recover name="Lumen's window"><Host app={run.app} picked={run.picked} shell={shell ?? undefined} onLeave={(why) => leave(why)} {search} /></Recover>
  {/key}
{:else if connect && Connect.c && shell}
  <Connect.c {shell} note={connect.note} {offered} onConnected={connected} />
{/if}

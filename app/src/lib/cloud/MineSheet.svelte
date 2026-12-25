<script lang="ts">
  // Round 22 (docs/CLOUD.md, "Her own machines"): Set Up Lumen on a machine she already has. One sheet, the ways open
  // for it (Run Command first on Azure; Over SSH; Paste a command), each asked here before anything runs:
  // - SSH: who to sign in as, the address and port; Read Its Host Key shows the key the first time; Accept Key and Set
  //   Up then runs the signed set-up there, and its steps come live (the same steps as a new server's).
  // - Paste: Make the Command gives one line with Copy, and Open Its Console opens the provider's page; then it waits
  //   for the machine to join.
  // - Run Command (Azure): Run It.
  // A page in Settings on a computer, a dialog on a phone and a Fold (SetPage), its foot always in view.
  import '../screens/work.css';
  import SetPage from '../screens/settings/SetPage.svelte';
  import Icon from '../ui/Icon.svelte';
  import { useApp } from '../state/context';
  import { shell } from '../shell';
  import { EngineError, type CloudHostKey, type CloudMachine, type CloudWay } from '../protocol/types';
  import { PROVIDER, WC, WM } from './words-cloud';
  import { cloud } from './cloud.svelte';

  let { machine, onDone }: { machine: CloudMachine; onDone: () => void } = $props();
  const app = useApp();

  // svelte-ignore state_referenced_locally
  const ways: CloudWay[] = machine.ways ?? [];
  // svelte-ignore state_referenced_locally
  let way = $state<CloudWay>(ways[0] ?? 'command');
  let user = $state('root');
  // svelte-ignore state_referenced_locally
  let address = $state(machine.address ?? '');
  let port = $state('22');
  let key = $state<CloudHostKey | null>(null);
  let reading = $state(false);
  let busy = $state(false);
  let error = $state('');
  let command = $state('');
  let until = $state(0);
  /** The record the set-up made: followed from Cloud's state as it goes. */
  let id = $state<string | null>(null);
  const x = $derived(id ? cloud.s?.servers.find((s) => s.id === id) : undefined);
  const pn = $derived(PROVIDER[machine.provider]);
  const portN = $derived(Number(port) || 22);

  const msg = (e: unknown) => (e instanceof EngineError ? e.message : String(e));
  async function readKey() {
    reading = true;
    error = '';
    key = null;
    try {
      key = await app.engine.call('cloud.hostKey', { provider: machine.provider, providerId: machine.providerId, ...(address && address !== machine.address ? { address } : {}), port: portN });
    } catch (e) {
      error = msg(e);
    } finally {
      reading = false;
    }
  }
  async function go() {
    busy = true;
    error = '';
    try {
      const r = await app.engine.call('cloud.setUp', {
        provider: machine.provider,
        providerId: machine.providerId,
        way,
        ...(way === 'ssh' ? { user: user.trim() || 'root', port: portN, hostKey: key?.fingerprint, ...(address && address !== machine.address ? { address } : {}) } : {}),
      });
      id = r.server.id;
      command = r.command ?? '';
      until = r.until ?? 0;
      if (way !== 'command') app.say(WM.started(machine.name));
    } catch (e) {
      error = msg(e);
    } finally {
      busy = false;
    }
  }
  async function copy() {
    try {
      await navigator.clipboard.writeText(command);
      app.say(WM.copied);
    } catch {
      app.say(WC.copyFailed);
    }
  }
  const day = (t: number) => new Date(t).toLocaleString([], { weekday: 'short', hour: '2-digit', minute: '2-digit' });
  const stepIcon = (s: string) => (s === 'done' ? 'circle-check' : s === 'failed' ? 'circle-x' : s === 'working' ? 'loader-circle' : '');
  const started = $derived(!!id);
  const joined = $derived(x?.stage === 'joined');
  const failed = $derived(x?.stage === 'failed' || x?.stage === 'gone');
  const canGo = $derived(!busy && (way !== 'ssh' || (!!key && !!user.trim())));
</script>

<SetPage title={WM.title(machine.name)} cls="cld clsteps clmine" dlg="dialog ask wide" fill onClose={onDone}>
  <div class="cldf">
    <div class="cldb">
      <p class="snote cllead">{WM.lead}</p>
      <p class="hint clmlinux"><Icon name="info" size={14} />{WM.linuxOnly}</p>

      {#if !started}
        <span class="lab" id="cl-way">{WM.how}</span>
        <div class="clways" role="radiogroup" aria-labelledby="cl-way">
          {#each ways as w (w)}
            <button type="button" class="opt k clway" class:on={way === w} role="radio" aria-checked={way === w} data-way={w} onclick={() => { way = w; error = ''; }}>
              <span class="r"></span>
              <span class="clot"><b>{WM.way[w]}</b><span>{WM.wayLine[w]}</span></span>
            </button>
          {/each}
        </div>

        {#if way === 'ssh'}
          <div class="clsshf">
            <label class="clfl"><span class="lab">{WM.user}</span><input class="field mono" bind:value={user} autocomplete="off" spellcheck="false" oninput={() => (key = null)} /></label>
            <label class="clfl clgrow"><span class="lab">{WM.address}</span><input class="field mono" bind:value={address} autocomplete="off" spellcheck="false" oninput={() => (key = null)} /></label>
            <label class="clfl clport"><span class="lab">{WM.port}</span><input class="field mono" bind:value={port} inputmode="numeric" autocomplete="off" oninput={() => (key = null)} /></label>
          </div>
          <p class="hint">{WM.userHelp}</p>
          {#if key}
            <div class="card clkey" role="status">
              <span class="lab">{WM.keyHead}</span>
              <code class="mono clfp">{key.kind} {key.fingerprint}</code>
              <span class="hint">{key.known ? WM.keyKnown : WM.keyNew(key.kind)}</span>
              {#if !key.known}<span class="hint">{WM.keyWhere}</span><code class="mono clkw">{WM.keyCmd}</code>{/if}
            </div>
            <p class="hint">{WM.connectAsk(user.trim() || 'root', key.address)}</p>
          {:else}
            <button type="button" class="btn out k clread" aria-busy={reading} onclick={readKey}><Icon name="key-round" size={14} />{reading ? WM.reading : WM.readKey}</button>
          {/if}
        {:else if way === 'run-command'}
          <p class="hint">{WM.runAsk}</p>
        {/if}
      {:else if way === 'command' && command}
        <span class="lab">{WM.commandHead}</span>
        <pre class="cllog mono clcmd" aria-label={WM.commandHead}>{command}</pre>
        <p class="hint">{WM.commandNote} {day(until)}.</p>
        <div class="row clcmdk">
          <button type="button" class="btn out k clcopy" onclick={copy}><Icon name="copy" size={14} />{WM.copy}</button>
          {#if machine.console}<button type="button" class="btn out k clcons" onclick={() => void shell.openUrl(machine.console!).catch(() => {})}><Icon name="external-link" size={14} />{WM.console}</button>{/if}
        </div>
        {#if machine.provider === 'hetzner'}<p class="hint">{WM.consoleHetzner}</p>{/if}
      {/if}

      {#if started && x}
        <div class="clmst" role="status" aria-live="polite">
          {#if joined}
            <p class="clmw ok"><Icon name="circle-check" size={15} />{WM.joined(machine.name)}</p>
          {:else if failed}
            <p class="clmw bad" role="alert"><Icon name="circle-x" size={15} /><span><b>{WM.failed}</b>{x.problem ? ': ' + x.problem : ''}</span></p>
          {:else}
            <p class="clmw"><Icon name="loader-circle" size={15} />{WM.waiting}</p>
            <p class="hint">{WM.waitingLine}</p>
          {/if}
          {#if x.setup}
            <ol class="clsl" aria-label={WM.steps}>
              {#each x.setup.steps as s (s.id)}
                <li class="clstep {s.state}" data-step={s.id} data-state={s.state}>
                  <span class="clsi" aria-hidden="true">{#if stepIcon(s.state)}<Icon name={stepIcon(s.state)} size={15} />{:else}<span class="clring"></span>{/if}</span>
                  <span class="clsn"><b>{WC.step[s.id]}</b>{#if s.why}<span class="clsline clbad">{s.why}</span>{/if}</span>
                  <span class="clst2">{WC.stepState[s.state]}</span>
                </li>
              {/each}
            </ol>
            {#if x.setup.log?.length}<pre class="cllog mono clmlog" role="log" aria-label={WC.logHead}>{x.setup.log.slice(-8).join('\n')}</pre>{/if}
          {/if}
        </div>
      {/if}

      {#if error}<div class="said" role="alert"><b>{WM.failed}</b><pre class="mono">{error}</pre></div>{/if}
    </div>
    <div class="clfoot">
      <p class="clcost">{WM.where([pn, machine.size, machine.place])}</p>
      <div class="row">
        {#if !started}
          <button type="button" class="btn out k" onclick={onDone}>{WM.cancel}</button>
          {#if way === 'command'}
            <button type="button" class="btn pri k clgo" aria-busy={busy} onclick={go}>{busy ? WM.making : WM.make}</button>
          {:else if way === 'ssh'}
            <button type="button" class="btn pri k clgo" aria-disabled={!canGo} aria-busy={busy} onclick={() => canGo && go()}>{WM.connect}</button>
          {:else}
            <button type="button" class="btn pri k clgo" aria-busy={busy} onclick={go}>{WM.run}</button>
          {/if}
        {:else}
          {#if way === 'command' && failed}<button type="button" class="btn out k" onclick={() => { id = null; command = ''; }}>{WM.newCommand}</button>{/if}
          <button type="button" class="btn pri k" onclick={onDone}>{joined ? WM.done : WM.close}</button>
        {/if}
      </div>
    </div>
  </div>
</SetPage>

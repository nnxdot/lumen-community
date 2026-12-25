<script lang="ts">
  // The diagnostics file (HEALTH.md; SHELL-40, CONNECT-34): what goes in, ticked by her (the engine's log, paths, names);
  // the whole file shown as it will be saved, scrubbed by the engine and, for this app's own lines, here; then Copy or
  // Save the file (the system's save dialog on a computer, Android's own on a phone, a download in a browser). Lumen
  // uploads nothing.
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { getShell } from '../../shell/index';
  import type { CrashRecord } from '../../protocol/types';
  import { APP_VERSION } from '../../state/settings';
  import { liveReconnects } from '../../recover/log';
  import { WH } from './words-health';
  import R9Sheet from './R9Sheet.svelte';
  import { readPhone, type ThisPhone } from './this-phone';
  import { WAB } from '../../words-about';

  let { onClose, crashes }: { onClose: () => void; crashes: (CrashRecord & { app?: boolean })[] } = $props();
  const app = useApp();
  let log = $state(true);
  let paths = $state(false);
  let names = $state(false);
  let text = $state('');
  let name = $state('lumen-diagnostics.txt');
  let busy = $state(true);
  let n = 0;

  const OS: Record<string, string> = { mac: 'macOS', windows: 'Windows', linux: 'Linux', android: 'Android', ios: 'iOS' };
  const when = (t: number) => new Date(t).toISOString().slice(0, 16).replace('T', ' ') + ' UTC';
  // Round 15 (lane about): a phone's own system comes from its shell; `app.os` is a computer's guess and reads an
  // Android phone as Linux.
  function head(phone: ThisPhone | null): string {
    const machine = app.machines.find((m) => m.self)?.name ?? app.machineName ?? '';
    const left = [!names && 'the names of your computers, devices and projects', !paths && "paths outside Lumen's folder"].filter((x): x is string => !!x);
    const mine = crashes.filter((c) => c.app);
    return [
      'Lumen Next: diagnostics',
      `Made ${when(Date.now())} on this device. Lumen sends nothing. This file goes where you choose.`,
      WH.reportLeft(left),
      '',
      'This app',
      `  Lumen Next ${APP_VERSION} on ${phone ? WAB.systemLine(OS[phone.os] ?? phone.os, phone.version) : (OS[app.os] ?? app.os)}, ${app.layout === 'computer' ? 'a computer' : app.layout === 'fold' ? 'an open Fold' : 'a phone'}${app.client ? `, steering ${names && machine ? machine : 'a computer'}` : ", this computer's own app"}`,
      `  Connection: ${app.status}`,
      ...liveReconnects().map(r => `    ${when(r.at)}  Live updates reconnected ${r.seconds} s after two unanswered checks.`),
      `  Crash records of this app: ${mine.length ? '' : 'none'}`,
      ...mine.map((c) => `    ${when(c.at)}  ${c.words}${c.place ? ` (${c.place})` : ''}`),
      '',
    ].join('\n');
  }
  async function make() {
    const k = ++n;
    busy = true;
    try {
      const [r, phone] = await Promise.all([app.engine.call('health.report', { log, paths, names }), app.client ? readPhone() : null]);
      if (k !== n) return;
      text = `${head(phone)}\n${r.text}\n`;
      name = r.name;
    } catch (e) {
      app.fail(e);
    } finally {
      if (k === n) busy = false;
    }
  }
  $effect(() => {
    void [log, paths, names];
    void make();
  });
  function copy() {
    navigator.clipboard?.writeText(text).catch(() => {});
    app.say(WH.copiedReport);
  }
  async function save() {
    try {
      const sh = await getShell();
      if (await sh.saveFile(name, text, 'text/plain')) {
        app.say(WH.savedReport);
        onClose();
      }
    } catch (e) {
      app.fail(e);
    }
  }
  const ticks = $derived([
    { on: log, set: (v: boolean) => (log = v), b: WH.tickLog, s: WH.tickLogLine },
    { on: paths, set: (v: boolean) => (paths = v), b: WH.tickPaths, s: WH.tickPathsLine },
    { on: names, set: (v: boolean) => (names = v), b: WH.tickNames, s: WH.tickNamesLine },
  ]);
</script>

<R9Sheet title={WH.reportTitle} {onClose} wide cls="hlsheet hlrep">
  <div class="hlticks">
    {#each ticks as t (t.b)}
      <button class="sw k" role="switch" aria-checked={t.on} onclick={() => t.set(!t.on)}>
        <span class="bx" class:on={t.on}>{#if t.on}<Icon name="check" size={10} />{/if}</span>
        <span class="swt"><b>{t.b}</b><span>{t.s}</span></span>
      </button>
    {/each}
  </div>
  <p class="hlout"><Icon name="shield-check" size={14} />{WH.reportOut}</p>
  <textarea class="hltext" readonly aria-busy={busy} aria-label={WH.reportTitle} value={text || WH.reading}></textarea>
  <div class="hlsk end">
    <span class="hlname num">{name}</span>
    <span class="sp"></span>
    <button class="btn out k" disabled={busy || !text} onclick={copy}><Icon name="copy" size={15} />{WH.copy}</button>
    <button class="btn pri k" disabled={busy || !text} onclick={save}><Icon name="download" size={15} />{WH.save}</button>
  </div>
</R9Sheet>

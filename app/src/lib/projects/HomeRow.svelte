<script lang="ts">
  // Settings, Projects: where new projects go on this computer (PROJECTS.md). Chosen only here, in the computer's own
  // Lumen (the system's folder picker; a typed path in a browser); a phone shows its computer's, and says it's chosen
  // there.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import Prompt from '../screens/Prompt.svelte';
  import { shell } from '../shell';
  import type { Machine, ProjectsHome } from '../protocol/types';
  import { WPJH as WPJ } from './words-home';
  import { keysCss } from './keys-css';

  keysCss();

  let { machine }: { machine?: Machine } = $props();
  const app = useApp();
  const remote = $derived(machine && !machine.self);
  const editable = $derived(!app.client && !remote);
  const name = $derived((machine?.self && !app.client && app.settings?.machineName) || machine?.name || app.machineName || 'this computer');
  let home = $state<ProjectsHome | null>(null);
  let typing = $state(false);
  let failed = $state(false);
  $effect(() => {
    const online = machine?.online !== false;
    const params = remote ? { machineId: machine?.id } : {};
    home = null;
    failed = !online;
    if (!online) return;
    let current = true;
    void app.engine.call('project.home', params).then(
      r => { if (current) home = r; },
      () => { if (current) failed = true; },
    );
    return () => { current = false; };
  });
  async function set(folder: string) {
    if (!editable) return;
    try {
      home = await app.engine.call('project.homeSet', { folder });
      if (home.folder) app.say(WPJ.homeSaved(home.folder));
    } catch (e) {
      app.fail(e);
    }
  }
  async function choose() {
    if (!shell.on) return void (typing = true);
    const f = await shell.pickFolder(WPJ.homePick).catch(() => null);
    if (f) await set(f);
  }
</script>

{#if home || failed}
  <div class="pjhome card fl">
    <span class="pjhi"><Icon name="folder" size={16} /></span>
    <span class="pjht">
      <b>{WPJ.homeHead}</b>
      <small class="bidi">{name}</small>
      {#if failed}<small>{WPJ.homeUnavailable}</small>{:else if home?.folder}<code class="mono" data-tip={home.folder}>{home.folder}</code>{:else if home}<span class="pjun">{WPJ.homeUnset}</span>{/if}
      {#if !failed}<small>{editable ? WPJ.homeHelp : WPJ.homeReadOnly(name)}</small>{/if}
    </span>
    {#if editable && home}<button class="btn out sm k" onclick={choose}>{home.folder ? WPJ.homeChange : WPJ.homeChoose}</button>{/if}
  </div>
{/if}
{#if typing && editable}
  <Prompt title={WPJ.homePick} action={WPJ.savePath} mono value={home?.folder ?? home?.suggested ?? ''} placeholder={app.os === 'windows' ? WPJ.pathPhWin : WPJ.pathPh} onDone={(v) => { typing = false; if (v?.trim()) void set(v.trim()); }} />
{/if}


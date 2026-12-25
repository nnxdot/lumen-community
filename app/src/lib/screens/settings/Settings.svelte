<script lang="ts">
  // Settings (docs/SETTINGS.md) on a phone and a Fold: a page of its own on a phone and the right page on a Fold, its
  // parts as pills that scroll sideways. A computer has it as its own pop-up (SettingsDialog.svelte). Loaded the first
  // time it is opened, with its own stylesheet.
  import { useApp } from '../../state/context';
  import type { SettingsTab } from '../../state/app.svelte';
  import Icon from '../../ui/Icon.svelte';
  import { WS } from '../../words-settings';
  import { paneMotion } from './pane-motion';
  import Parts from './Parts.svelte';
  import { settingsGroups, shownPane } from './settings-groups';
  import './health-tab';
  import '../../import/import-tab';
  import '../../addons-manage/addons-tab';

  const app = useApp();
  // Round 23 (lane shell): the panes of the four groups, in their order (settings-groups.ts); the keys are a computer's,
  // so a phone and a Fold do not list them. Old 'general' opens Inbox.
  const tabs = $derived(settingsGroups((f) => app.has(f), false, !!app.guest).flatMap((g) => g.panes));
  const shown = $derived(shownPane(app.settingsTab, tabs));
  const tab = $derived<SettingsTab>(app.settingsTab === 'memory' ? 'memory' : shown);
</script>

<div class="pnav">
  <div class="rowx">
    <button class="rb k" aria-label={WS.close} onclick={() => app.back()}><Icon name={app.layout === 'fold' ? 'x' : 'chevron-left'} size={19} /></button>
    <span class="mid">{WS.title}</span>
  </div>
</div>
<div class="pdet sett">
  <div class="ptabs" role="tablist" aria-label={WS.title}>
    {#each tabs as t (t)}
      <button class="k" class:on={shown === t} role="tab" aria-selected={shown === t} onclick={() => (app.settingsTab = t)}>{WS.tabs[t]}</button>
    {/each}
  </div>
  <div use:paneMotion={tabs.indexOf(shown)} role="tabpanel" aria-label={WS.tabs[shown]}><Parts {tab} /></div>
</div>

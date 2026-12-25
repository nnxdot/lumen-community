<script lang="ts">
  // Settings' parts, the same in the pop-up on a computer and on the page of a phone and a Fold: the part asked for,
  // with what the engine is (and its ACP list) read when Settings opens and again when the agents change.
  import { useApp } from '../../state/context';
  import type { SettingsTab } from '../../state/app.svelte';
  import { readSettings, type EngineAbout } from '../../state/settings';
  // Inbox keeps the threads key. The conversation and voice controls now have their own routes.
  import Threads from './Threads.svelte';
  // The agents' and the projects' parts load when first picked (the agents' with its install and sign-in flows) (lane fix: Settings' cap);
  // its stylesheet comes with Settings' own, so a part loaded later adds none to a first page.
  import './setup.css';
  import SectionArt from './SectionArt.svelte';
  import AccountLoading from '../../account/AccountLoading.svelte';
  import SkillRows from '../../tools/SkillRows.svelte';
  import DevicesPart from './DevicesPart.svelte';
  import Keys from './Keys.svelte';
  import Recover from '../../recover/Recover.svelte';
  /** A page whose code couldn't be loaded: its boundary says so (Recover.svelte). */
  const fail = (e: unknown): never => {
    throw e instanceof Error ? e : new Error(String(e));
  };
  // Memory, Notifications and About (with its updates and its game) load when first picked too (lane fix2: Settings'
  // cap, after wave 3 added voice to General): Settings first opens on Threads, which shows none of them.

  let { tab }: { tab: SettingsTab } = $props();
  const app = useApp();
  let about = $state.raw<EngineAbout | null>(null);
  let read = $state(false);
  $effect(() => {
    void app.agents;
    void readSettings(app).then((r) => {
      about = r;
      read = true;
    });
  });
</script>

<!-- Round 16 (recover): each page in a boundary of its own: one that throws says so in its place, and the others,
     and Settings, go on. A page whose code didn't load says so too ({:catch}). -->
{#key tab}<Recover name={`Settings, ${tab}`}>
<SectionArt pane={tab === 'general' ? 'threads' : tab === 'memory' ? 'projects' : tab} />
{#if tab === 'general' || tab === 'threads' || tab === 'conversations' || tab === 'voice'}<Threads section={tab === 'general' ? 'threads' : tab} />
{:else if tab === 'appearance'}{#await import('./Appearance.svelte') then m}<m.default />{:catch e}{fail(e)}{/await}
{:else if tab === 'spending'}{#await import('./Spending.svelte') then m}<m.default />{:catch e}{fail(e)}{/await}
{:else if tab === 'agents'}{#await import('./Agents.svelte') then m}<m.default {about} />{:catch e}{fail(e)}{/await}
{:else if tab === 'memory'}{#await import('./Memory.svelte') then m}<m.default />{:catch e}{fail(e)}{/await}
{:else if tab === 'projects'}{#await import('./Projects.svelte') then m}<m.default />{:catch e}{fail(e)}{/await}
{:else if tab === 'devices'}<DevicesPart />
{:else if tab === 'keys'}<Keys />
{:else if tab === 'notifications'}{#await import('./Notifications.svelte') then m}<m.default />{:catch e}{fail(e)}{/await}
{:else if tab === 'skills'}
  {#await import('../../tools/ToolsPart.svelte')}
    <SkillRows list label="Loading Skills & MCP…" />
  {:then m}<m.default skills />{:catch e}{fail(e)}{/await}
{:else if tab === 'tools'}{#await import('../../tools/ToolsPart.svelte') then m}<m.default />{:catch e}{fail(e)}{/await}
{:else if tab === 'cloud'}{#await import('../../cloud/CloudPart.svelte') then m}<m.default />{:catch e}{fail(e)}{/await}
{:else if tab === 'profile'}{#await import('./ProfilePane.svelte')}<AccountLoading profile />{:then m}<m.default />{:catch e}{fail(e)}{/await}
{:else if tab === 'account'}{#await import('./Account.svelte')}<AccountLoading />{:then m}<m.default />{:catch e}{fail(e)}{/await}
{:else if tab === 'health'}{#await import('./Health.svelte') then m}<m.default />{:catch e}{fail(e)}{/await}
{:else if tab === 'addons'}{#await import('../../addons-manage/AddonsPart.svelte') then m}<m.default />{:catch e}{fail(e)}{/await}
{:else if tab === 'import'}{#await import('../../import/ImportPart.svelte') then m}<m.default />{:catch e}{fail(e)}{/await}
{:else}{#await import('./About.svelte') then m}<m.default {about} {read} />{:catch e}{fail(e)}{/await}{/if}
</Recover>{/key}

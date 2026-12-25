<script lang="ts">
  // Round 19, lane addons-manage: adding an add-on from Settings → Add-ons, as a page in Settings (SetPage). An example
  // (origin `mine`) is the install card's ticks and Allow (`addon.installExample` with what is ticked). A file someone
  // gave her (origin `imported`, ADDONS.md §1.7) comes as screens only: its page lists what it asks for, nothing is
  // ticked and nothing can be, and Import adds it with no permission at all (`addon.install`); she grants each one
  // later on its page.
  import { untrack } from 'svelte';
  import { useApp } from '../state/context';
  import SetPage from '../screens/settings/SetPage.svelte';
  import { addonsOf, allTicks, grantCount, ticked } from './store.svelte';
  import type { AddonInfo } from './standin';
  import { WAD } from './words';
  import InstallBody from './InstallBody.svelte';
  import './addons.css';

  let { addon: a, file, example = false, onClose }: { addon: AddonInfo; file?: unknown; example?: boolean; onClose: () => void } = $props();
  const app = useApp();
  const st = addonsOf(app);
  let keep = $state(untrack(() => (example ? allTicks(a.asked) : new Set<string>())));
  let busy = $state(false);
  let problems = $state<string[]>([]);
  async function go() {
    if (busy) return;
    busy = true;
    try {
      if (example) {
        const r = await st.installExample(a.id, a.version, ticked(a.asked, keep));
        app.say(WAD.allowed(r.name));
      } else {
        const r = await st.install(file);
        app.say(WAD.imported(r.name));
      }
      onClose();
    } catch (e) {
      problems = [e instanceof Error ? e.message : String(e)];
    } finally {
      busy = false;
    }
  }
</script>

<SetPage title={example ? WAD.addExample(a.name) : WAD.importTitle(a.name)} lead={example ? WAD.nothingRuns : WAD.importLead} cls="adm-page adm-inst" dlg="dialog adm-dlg sett" scrollDialog {onClose}>
  <div class="adm adm-pg" data-install={a.id}>
    {#if !example}<p class="snote out adm-note">{WAD.importLine}</p>{/if}
    <div class="card adm-instcard">
      <InstallBody addon={a} mode={example ? 'tick' : 'read'} bind:keep />
      {#if example}<p class="adm-pick">{WAD.pickLine}</p>{/if}
    </div>
    {#if problems.length}
      <div class="adm-problems" role="alert"><p>{example ? WAD.addFailed : WAD.importBad(problems.length)}</p><ul>{#each problems as p, i (i)}<li class="bidi">{p}</li>{/each}</ul></div>
    {/if}
    <div class="adm-foot">
      <button class="btn pri k adm-go" aria-disabled={busy} onclick={go}>{example ? WAD.allowWith(grantCount(ticked(a.asked, keep))) : WAD.importKey2}</button>
      <button class="btn out k" onclick={onClose}>{WAD.notNow}</button>
    </div>
  </div>
</SetPage>

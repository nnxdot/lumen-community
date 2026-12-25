<script lang="ts">
  // UPDATES.md: Restart to update with turns working asks first. Restarting stops the engine this app started, and
  // every working turn with it; or the app restarts once every turn has ended.
  // r12-settings: a page in Settings (Updates), the dialog it was over the main window (SetPage.svelte).
  import SetPage from './SetPage.svelte';
  import { useApp } from '../../state/context';
  import { WU } from '../../words-updates';
  import { restart, ups } from '../../state/updates.svelte';

  const app = useApp();
  const st = ups(app);
  let open = $state(true);
  const n = $derived(Math.max(1, app.working));
  function close() {
    open = false;
    st.asking = false;
  }
</script>

{#if open}
  <SetPage title={WU.askTitle(n)} cls="updask spask" onClose={close}>
    <p class="spaskt">{app.has('kept-runs') ? WU.askKeeps(n) : WU.askText(n)}</p>
    <div class="row spkeys">
      <button class="btn out k" onclick={close}>{WU.cancel}</button>
      <button class="btn out k" onclick={() => restart(app, 'now')}>{WU.now}</button>
      <button class="btn pri k" onclick={() => { open = false; void restart(app, 'whenDone'); }}>{WU.whenDone}</button>
    </div>
  </SetPage>
{/if}

<script lang="ts">
  // THREAD-52: an agent asks for a secret (the current Lumen's SecretCard): what it is and what for, a hidden field,
  // where it goes, Don't share and Save. The value stays in this field alone (never in the app's state, a draft or
  // the composer), is sent once, and is cleared when the card goes. Password managers and the keyboard's learning
  // are kept away from it.
  import type { SecretPending } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import SecretName from './SecretName.svelte';
  import { answerSecret } from './qstate.svelte';
  import { WK } from '../../words-cards';

  let { id, pd, phone = false, compact = false }: { id: string; pd: SecretPending; phone?: boolean; compact?: boolean } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const name = $derived(app.agentName(s?.agentId));
  let value = $state('');
  let shown = $state(false);
  let sending = $state(false);
  const file = $derived(pd.file ?? '.env');
  const where = $derived(pd.delivery === 'env-file' ? (pd.ignored ? WK.toFile(file, name) : WK.toFileAdded(file, name)) : s?.agentId === 'harness' ? WK.toPrism : WK.toAgent(name));
  async function save() {
    if (!value || sending) return;
    sending = true;
    const v = value;
    value = '';
    if (!(await answerSecret(app, id, pd, v))) sending = false;
  }
  $effect(() => () => {
    value = '';
  });
</script>

<div class="secret" class:ph1={phone} class:compact>
  {#if compact}
    <div class="sch"><Icon name="key-round" size={15} class="amber" /><b class="bidi">{WK.needsLead(name)}<SecretName name={pd.name} /></b></div>
    {#if pd.purpose}<p class="spurp">{pd.purpose}</p>{/if}
  {:else if pd.purpose}
    <p class="spurp">{pd.purpose}</p>
  {/if}
  <form class="sfield" onsubmit={(e) => (e.preventDefault(), void save())}>
    <input
      type={shown ? 'text' : 'password'}
      class="mono"
      placeholder={WK.secretPh}
      aria-label={pd.name}
      bind:value
      autocomplete="off"
      autocapitalize="off"
      autocorrect="off"
      spellcheck="false"
      data-1p-ignore
      data-lpignore="true"
      data-form-type="other"
      enterkeyhint="done"
    />
    <button type="button" class="ib k" aria-label={shown ? WK.hide : WK.show} data-tip={shown ? WK.hide : WK.show} onclick={() => (shown = !shown)}><Icon name={shown ? 'eye-off' : 'eye'} size={15} /></button>
  </form>
  <p class="swhere"><Icon name="lock" size={14} /><span>{where}</span></p>
  {#if !phone}
    <div class="keys skeys">
      <button class="btn pri k" aria-disabled={!value || sending} data-tip={value ? undefined : WK.saveWhy} onclick={save}><Icon name="lock" size={15} />{WK.save}</button>
      <button class="btn out k" aria-disabled={sending} onclick={() => answerSecret(app, id, pd, null)}>{WK.dontShare}</button>
    </div>
  {:else}
    <!-- On a phone the keys sit under the field, where the keyboard leaves them in view, not at the page's foot. -->
    <div class="two sinl">
      <button class="no plain k" aria-disabled={sending} onclick={() => answerSecret(app, id, pd, null)}>{WK.dontShare}</button>
      <button class="yes k" aria-disabled={!value || sending} onclick={save}><Icon name="lock" size={17} />{WK.save}</button>
    </div>
  {/if}
</div>

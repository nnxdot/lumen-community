<script lang="ts">
  // Round 19, lane addons-manage (ADDONS.md §1.5, §4 `addon.secret`): one of an add-on's secrets. Its name, whether it
  // has a value, and a hidden field to type one; Save sends it once and empties the field. There is no way to read a
  // value back: the engine never sends one, and this field never holds a value after it is sent or when the page goes.
  // Kept away from password managers and the keyboard's learning, as an agent's secret card is.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { addonsOf } from './store.svelte';
  import type { AddonInfo } from './standin';
  import { WAD } from './words';

  let { addon, name }: { addon: AddonInfo; name: string } = $props();
  const app = useApp();
  const st = addonsOf(app);
  let value = $state('');
  let shown = $state(false);
  let sending = $state(false);
  let saved = $state(false);
  const isSet = $derived(saved || !!addon.secretsSet?.includes(name));
  async function save() {
    if (!value || sending) return;
    sending = true;
    const v = value;
    value = '';
    shown = false;
    try {
      await st.secret(addon.id, name, v);
      saved = true;
      app.say(WAD.secretSaved(name));
    } catch (e) {
      app.fail(e);
    } finally {
      sending = false;
    }
  }
  $effect(() => () => {
    value = '';
  });
</script>

<form class="srow adm-secret" data-secret={name} onsubmit={(e) => (e.preventDefault(), void save())}>
  <span class="sl mono ell" data-tip={name}>{name}</span>
  <span class="adm-sf">
    <span class="adm-sstate" class:set={isSet}>{#if isSet}<Icon name="check" size={13} />{WAD.secretSet}{:else}{WAD.secretNotSet}{/if}</span>
    <input
      class="field mono"
      type={shown ? 'text' : 'password'}
      placeholder={WAD.secretPh}
      aria-label={name}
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
    <button type="button" class="ib k" aria-label={shown ? WAD.secretHide : WAD.secretShow} data-tip={shown ? WAD.secretHide : WAD.secretShow} onclick={() => (shown = !shown)}><Icon name={shown ? 'eye-off' : 'eye'} size={15} /></button>
    <button type="submit" class="btn out sm k adm-ssave" aria-disabled={!value || sending} data-tip={value ? undefined : WAD.secretWhy}>{isSet ? WAD.secretReplace : WAD.secretSave}</button>
  </span>
</form>

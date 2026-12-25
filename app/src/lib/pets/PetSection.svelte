<script lang="ts">
  // Round 24, lane pets (item 18): Settings → Appearance → Composer pet, as drawn (drawings/composer-pets.html, "Choose
  // one"): the pets as tiles (None, the default, Mochi, Byte, Pip, Tuft, then hers), "Each agent brings its own pet",
  // Move and Sides; Import… beside her own. Every part is this device's own choice; her pets are
  // the computer's where it keeps them (pets.svelte.ts). Mounted by one line in screens/settings/Appearance.svelte.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { pets, SIDES, type Side } from './pets.svelte';
  import { BUILT_IN } from './sprites';
  import { WPET } from './words-r24-pets';
  import PetPic from './PetPic.svelte';
  import PetImport from './PetImport.svelte';
  import './pets-settings.css';

  const app = useApp();
  pets.attach(app);
  void pets.refresh();
  const touch = $derived(app.layout !== 'computer');
  const choices = $derived(['none', ...BUILT_IN, ...pets.kept.map((k) => k.pet.id)]);
  const nameOf = (id: string) => (id === 'none' ? WPET.none : (WPET.names[id] ?? pets.keptPet(id)?.name ?? id));
  const own = $derived(pets.keptPet(pets.chosen));
  let importing = $state(false);

  function arrows(e: KeyboardEvent, list: readonly string[], now: string, pick: (x: string) => void) {
    const d = e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    const next = list[(list.indexOf(now) + d + list.length) % list.length];
    pick(next);
    (e.currentTarget as HTMLElement).querySelector<HTMLElement>(`[data-v="${next}"]`)?.focus();
  }
  async function remove(id: string) {
    const n = nameOf(id);
    try {
      await pets.remove(id);
      app.say(WPET.removed(n));
    } catch (e) {
      app.fail(e);
    }
  }
</script>

<div class="srow petrow" class:touch>
  <span class="sl" id="ap-pet">{WPET.title}<small>{WPET.help}</small></span>
  <span class="pet-tiles" role="radiogroup" aria-labelledby="ap-pet" tabindex="-1" onkeydown={(e) => arrows(e, choices, pets.chosen, (p) => pets.set({ pet: p }))}>
    {#each choices as p (p)}
      {@const on = pets.chosen === p}
      <button class="ap-tile pet-tile k" class:on role="radio" data-v={p} tabindex={on ? 0 : -1} aria-checked={on} onclick={() => pets.set({ pet: p })}>
        <span class="ap-tim" aria-hidden="true">{#if p === 'none'}<span class="pet-none"><Icon name="x" size={touch ? 18 : 14} /></span>{:else}<PetPic pet={pets.keptPet(p) ?? p} size={touch ? 30 : 26} />{/if}</span>
        <span class="ap-tn ell">{nameOf(p)}</span>
      </button>
    {/each}
  </span>
  <span class="pet-own">
    <button class="btn out sm k" onclick={() => (importing = true)}><Icon name="file-plus" size={14} />{WPET.import}</button>
    {#if own}<button class="btn out sm k" onclick={() => remove(own.id)}><Icon name="cl-trash" size={14} /><span class="ell">{WPET.remove(own.name)}</span></button>{/if}
  </span>
  {#if pets.kept.length && !pets.synced}<p class="pet-note">{WPET.keptHere}</p>{/if}
</div>
{#if pets.on}
  <button class="fl sw k petsw" role="switch" aria-checked={pets.prefs.perAgent} onclick={() => pets.set({ perAgent: !pets.prefs.perAgent })}>
    <span class="bx" class:on={pets.prefs.perAgent}>{#if pets.prefs.perAgent}<Icon name="check" size={10} />{/if}</span>
    <span class="swt"><b>{WPET.perAgent}</b><span>{own?.sheet ? WPET.perAgentPicture : WPET.perAgentHelp}</span></span>
  </button>
  <button class="fl sw k petsw" role="switch" aria-checked={pets.moves} aria-disabled={pets.reduce} onclick={() => !pets.reduce && pets.set({ move: !pets.prefs.move })}>
    <span class="bx" class:on={pets.moves}>{#if pets.moves}<Icon name="check" size={10} />{/if}</span>
    <span class="swt"><b>{WPET.move}</b><span>{pets.reduce ? WPET.moveReduced : WPET.moveHelp}</span></span>
  </button>
  <!-- Build 16 (Sam): on a phone and the Fold the pet stands over the send key (the left above the box is the
       toolbar's), so the side is the computer's choice only. -->
  {#if !touch}
  <div class="srow petside">
    <span class="sl" id="ap-pet-side">{WPET.sides}<small>{WPET.sidesHelp}</small></span>
    <span class="seg3 two" role="radiogroup" aria-labelledby="ap-pet-side" tabindex="-1" onkeydown={(e) => arrows(e, SIDES, pets.prefs.side, (x) => pets.set({ side: x as Side }))}>
      {#each SIDES as x (x)}
        <button class="k" role="radio" data-v={x} tabindex={pets.prefs.side === x ? 0 : -1} class:on={pets.prefs.side === x} aria-checked={pets.prefs.side === x} onclick={() => pets.set({ side: x })}>{WPET.side[x]}</button>
      {/each}
    </span>
  </div>
  {/if}
{/if}
{#if importing}<PetImport onDone={() => (importing = false)} />{/if}

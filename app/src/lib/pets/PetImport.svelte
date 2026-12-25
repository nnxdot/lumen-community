<script lang="ts">
  // Round 24, lane pets: Import a pet from her own picture or sprite sheet (import.ts). The file is read here; a
  // small PNG of the six moods is what is kept. A Codex-layout sheet's nine rows: she picks the row for each mood.
  import R9Sheet from '../screens/settings/R9Sheet.svelte';
  import Icon from '../ui/Icon.svelte';
  import { useApp } from '../state/context';
  import { makeSheet, readPicture, rowsFor, type Read } from './import';
  import { checkPet, PET_FORMAT, petId, type PetFile } from './format';
  import { pets } from './pets.svelte';
  import { BUILT_IN, MOODS } from './sprites';
  import { WPET } from './words-r24-pets';
  import PetPic from './PetPic.svelte';

  let { onDone }: { onDone: () => void } = $props();
  const app = useApp();
  let fileIn: HTMLInputElement | undefined = $state();
  let read = $state<Read | null>(null);
  let rows = $state<number[]>([]);
  let name = $state('');
  let error = $state('');
  let busy = $state(false);
  const pet = $derived.by<PetFile | null>(() => {
    if (!read || !rows.length) return null;
    const sheet = makeSheet(read, rows);
    if (!sheet) return null;
    return { format: PET_FORMAT, id: petId(name || 'my-pet', [...BUILT_IN, ...pets.kept.map((k) => k.pet.id)]), name: name.trim() || 'My pet', by: 'person', sheet };
  });

  async function chosen(f: File | undefined) {
    if (!f) return;
    error = '';
    read?.bitmap.close();
    read = null;
    busy = true;
    const r = await readPicture(f);
    busy = false;
    if ('error' in r) return void (error = WPET.bad[r.error] ?? WPET.bad.unreadable);
    read = r;
    rows = rowsFor(r.layout);
    name = f.name.replace(/\.[a-z0-9]+$/i, '').replace(/[^\p{L}\p{N} '-]+/gu, ' ').trim().slice(0, 40) || 'My pet';
  }
  function step(m: number, d: number) {
    if (!read) return;
    const n = read.layout.rows;
    rows = rows.map((r, i) => (i === m ? (r + d + n) % n : r));
  }
  async function keep() {
    if (!pet) return void (error = WPET.bad.heavy);
    const why = checkPet(pet);
    if (why.length) return void (error = why.join('; '));
    try {
      await pets.keep(pet);
      done();
    } catch (e) {
      app.fail(e);
    }
  }
  function done() {
    read?.bitmap.close();
    onDone();
  }
</script>

<R9Sheet title={WPET.importTitle} onClose={done} cls="petsheet">
  <div class="petimp">
    <p class="pet-help">{WPET.importHelp}</p>
    <div class="pet-keys">
      <button class="btn out k" onclick={() => fileIn?.click()} aria-busy={busy}><Icon name="file-plus" size={14} />{WPET.choose}</button>
      <input bind:this={fileIn} type="file" accept="image/png,image/jpeg,image/webp,image/gif" hidden onchange={() => void chosen(fileIn?.files?.[0])} />
    </div>
    {#if error}<p class="pet-err" role="alert">{error}</p>{/if}
    {#if read}
      <p class="pet-layout">{WPET.layout[read.layout.kind]}</p>
      <div class="pet-moods">
        {#each MOODS as m, i (m)}
          <div class="pet-mood">
            {#if pet}<PetPic {pet} mood={m} size={36} />{/if}
            <span class="pet-ml">{WPET.moods[m]}</span>
            {#if read.layout.rows > 1}
              <span class="pet-step">
                <button class="ib k" aria-label={WPET.prevRow(WPET.moods[m])} onclick={() => step(i, -1)}><Icon name="chevron-left" size={14} /></button>
                <span class="num">{WPET.rowFor} {rows[i] + 1}</span>
                <button class="ib k" aria-label={WPET.nextRow(WPET.moods[m])} onclick={() => step(i, 1)}><Icon name="chevron-right" size={14} /></button>
              </span>
            {/if}
          </div>
        {/each}
      </div>
      <label class="pet-name"><span>{WPET.name}</span><input class="field" bind:value={name} maxlength="40" /></label>
    {/if}
    <p class="pet-note">{WPET.ownArt}</p>
    <div class="pet-foot">
      <button class="btn out k" onclick={done}>{WPET.cancel}</button>
      <button class="btn pri k" aria-disabled={!pet} onclick={() => pet && void keep()}>{WPET.keep}</button>
    </div>
  </div>
</R9Sheet>

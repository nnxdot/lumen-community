<script lang="ts">
  import { accentNow } from '../../accent';
  import { useApp } from '../../state/context';
  import { looks } from '../../theme/looks.svelte';
  import Icon from '../../ui/Icon.svelte';
  import { presets, presetTheme, selectedPreset, type Preset } from './appearance-presets';
  import type { Size } from './prefs-r9';

  let { size, onSize }: { size: Size; onSize: (size: Size) => void } = $props();
  const app = useApp();
  const current = $derived(looks.shown.theme);
  const selected = $derived(selectedPreset(current, size));
  const available = $derived(looks.engineHas && !app.guest);
  let saving = $state(false);

  async function apply(p: Preset) {
    if (saving || !available || selected === p) return;
    saving = true;
    try {
      if (current.density !== p.density || current.shape.radius !== p.radius) {
        const source = $state.snapshot(current);
        const variant = presetTheme(source, p, looks.freeId('preset-' + p.name.toLowerCase()), accentNow());
        // Reuse a saved variant only if it still matches, including any custom CSS and marks.
        const previous = looks.themes.find(({ theme }) => theme.name === variant.name &&
          JSON.stringify({ ...theme, id: variant.id }) === JSON.stringify(variant));
        const saved = previous ?? await looks.save(variant, p.name + ' preset');
        if (looks.shownId !== source.id) return;
        await looks.use(saved.theme.id);
        if (looks.shownId !== saved.theme.id) return;
      }
      onSize(p.size);
      app.say(p.name + ' preset applied');
    } catch (e) {
      app.fail(e);
    } finally {
      saving = false;
    }
  }
</script>

<section aria-label="Appearance presets" aria-busy={saving}>
  <h4 class="hd" data-find="Appearance presets">Presets</h4>
  <div class="choices">
    {#each presets as p}
      <button type="button" class="k" aria-pressed={selected === p} aria-disabled={saving || !available}
        onclick={() => apply(p)} style:--sample={p.sample + 'px'} style:--pad={p.pad + 'px'} style:--curve={p.radius * 16 + 'px'}>
        <span class="sample" aria-hidden="true"><Icon name="inbox" size={p.sample} />Inbox</span>
        <span>{p.name}{#if selected === p}<Icon name="check" size={13} />{/if}</span>
      </button>
    {/each}
  </div>
  <small>{available ? 'Spacing and corners are saved in a theme copy. Text size changes on this device.' : 'Connect to a computer with theme editing to apply presets.'}</small>
</section>

<style>
  section { margin-block: 16px; container-type: inline-size; }
  .choices { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 7px; margin-block: 8px; }
  button {
    display: grid; grid-template-rows: 52px auto; align-items: center; padding: 5px 6px 9px;
    background: var(--color-raise); border: 1px solid var(--color-line); border-radius: var(--radius-12);
    font-size: 13px; font-weight: 600; min-width: 0;
  }
  span { display: flex; gap: 4px; align-items: center; justify-content: center; }
  .sample { font: 600 var(--sample)/1.2 var(--font-body); padding: var(--pad) 2px; border-radius: var(--curve); background: var(--color-acc-pale); color: var(--color-acc-tx); }
  button[aria-pressed=true] { border-color: var(--color-acc); box-shadow: inset 0 0 0 1px var(--color-acc); }
  small { color: var(--color-m1); font-size: 12px; }
  @container (max-width: 288px) {
    .choices { grid-template-columns: 1fr; }
    button { grid-template-columns: 1fr 1fr; grid-template-rows: auto; min-height: 48px; padding: 4px; }
  }
</style>

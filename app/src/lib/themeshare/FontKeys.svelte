<script lang="ts">
  // Round 18 (lane makeit; Sam: "that font selector … is horrible"): Make it yours' Fonts row. One compact key for each
  // of Text, Titles and Code, its font's name drawn in that font; it opens Lumen's own menu (a pop-up under the key on
  // a computer, a sheet on a phone and a Fold) holding FontList. A pick is a tweak (looks.tweak: the person's own copy
  // of a built-in or someone else's theme), and the menu closes on it.
  import { Popover } from 'bits-ui';
  import { tick } from 'svelte';
  import Icon from '../ui/Icon.svelte';
  import { byKey } from '../ui/input';
  import { useApp } from '../state/context';
  import { looks } from '../theme/looks.svelte';
  import { fontStack } from '../theme/compile';
  import { focusChosen, menuKeys } from '../screens/compose/nav';
  import R9Sheet from '../screens/settings/R9Sheet.svelte';
  import FontList from './FontList.svelte';
  import { WSH } from './words';
  import './share.css';
  import type { SharedTheme } from './share';

  const app = useApp();
  const touch = $derived(app.layout !== 'computer');
  const shown = $derived(looks.shown.theme as SharedTheme);
  type Slot = 'body' | 'title' | 'mono';
  const slots: [Slot, string][] = [['body', WSH.forBody], ['title', WSH.forTitle], ['mono', WSH.forMono]];
  let open = $state<Slot | null>(null);
  let pop = $state<HTMLElement | null>(null);
  const keys: Partial<Record<Slot, HTMLElement>> = {};

  async function pick(slot: Slot, fam: string) {
    open = null;
    if (touch) void tick().then(() => keys[slot]?.focus({ preventScroll: true }));
    if (shown.fonts[slot] === fam) return;
    try {
      await looks.tweak((t) => {
        t.fonts[slot] = fam;
        if (slot === 'title') t.fonts.titleCase = fam === 'Silkscreen' ? 'upper' : t.fonts.titleCase;
      });
    } catch (e) {
      app.fail(e);
    }
  }
  const label = (slot: Slot, name: string) => WSH.fontKey(slots.find((s) => s[0] === slot)?.[1] ?? '', shown.fonts[slot] ?? name);
</script>

{#snippet face(slot: Slot, name: string)}
  <span class="tsh-slot">{name}</span>
  <span class="tsh-face ell bidi" class:upper={slot === 'title' && shown.fonts.titleCase === 'upper'} style:font-family={fontStack(shown.fonts[slot])}>{shown.fonts[slot]}</span>
  <Icon name="chevron-down" size={13} class="tsh-chev" />
{/snippet}

<div class="srow tsh-row tsh-fonts" class:touch data-find={WSH.fonts}>
  <span class="sl" id="tsh-fonts">{WSH.fonts}<small>{WSH.fontsHint}</small></span>
  <span class="tsh-fks" role="group" aria-labelledby="tsh-fonts">
    {#each slots as [slot, name] (slot)}
      {#if touch}
        <button type="button" class="k tsh-fk" data-slot={slot} bind:this={keys[slot]} aria-haspopup="dialog" aria-label={label(slot, name)} onclick={() => (open = slot)}>{@render face(slot, name)}</button>
      {:else}
        <Popover.Root open={open === slot} onOpenChange={(o) => (open = o ? slot : open === slot ? null : open)}>
          <Popover.Trigger class="k tsh-fk" data-slot={slot} aria-haspopup="dialog" aria-label={label(slot, name)}>{@render face(slot, name)}</Popover.Trigger>
          <Popover.Portal>
            <Popover.Content
              class={byKey() ? 'pop tsh-fpop still' : 'pop tsh-fpop'}
              side="bottom"
              align="end"
              sideOffset={6}
              collisionPadding={8}
              aria-label={WSH.fontFor(name)}
              bind:ref={pop}
              onOpenAutoFocus={(e) => {
                e.preventDefault();
                void tick().then(() => focusChosen(pop));
              }}
              onkeydown={(e) => menuKeys(e, pop)}
            >
              <FontList chosen={shown.fonts[slot]} what={name} onpick={(f) => void pick(slot, f)} />
            </Popover.Content>
          </Popover.Portal>
        </Popover.Root>
      {/if}
    {/each}
  </span>
</div>

{#if touch && open}
  {@const slot = open}
  {@const name = slots.find((s) => s[0] === slot)?.[1] ?? ''}
  <R9Sheet title={WSH.fontFor(name)} cls="tsh-fsheet" onClose={() => (open = null)}>
    <FontList touch chosen={shown.fonts[slot]} what={name} onpick={(f) => void pick(slot, f)} />
  </R9Sheet>
{/if}

<script lang="ts" module>
  export type PickOption = { value: string; label: string; disabled?: boolean };
</script>

<script lang="ts">
  // Round 18, lane shell (Sam's 03: Pace opened Android's own Material menu): a choice of one among a few, drawn as
  // Lumen's menu (Bits UI's dropdown, as ui/Menu.svelte: focus, arrow keys, type to find, Esc, outside press) in
  // place of a native <select>. The key reads as a field with its value and a chevron; the menu is a group of radio
  // items, the chosen one checked, so a screen reader says "Pace: Usual, menu" and then "Faster, radio, 3 of 3".
  import { DropdownMenu } from 'bits-ui';
  import Icon from './Icon.svelte';
  import { MenuPop } from '../state/lazy.svelte';
  import './pick.css';

  let {
    value,
    options,
    onpick,
    label,
    id,
    pick = '',
    cls = '',
    disabled = false,
    align = 'start',
  }: { value: string; options: PickOption[]; onpick: (v: string) => void; label: string; id?: string; pick?: string; cls?: string; disabled?: boolean; align?: 'start' | 'end' | 'center' } = $props();
  let open = $state(false);
  const shown = $derived(options.find((o) => o.value === value)?.label ?? options[0]?.label ?? '');
  $effect(() => {
    if (open) void MenuPop.get();
  });
  const Pop = $derived(MenuPop.c);
</script>

<DropdownMenu.Root bind:open>
  <DropdownMenu.Trigger {id} class="field pickf k {cls}" data-pick={pick || undefined} aria-label="{label}: {shown}" {disabled} onpointerenter={() => void MenuPop.get()} onfocus={() => void MenuPop.get()}>
    <span class="pkv ell bidi">{shown}</span><Icon name="chevron-down" size={14} class="pkc" />
  </DropdownMenu.Trigger>
  {#if Pop}
    <Pop {align} popCls="pickpop">
      <DropdownMenu.RadioGroup {value} onValueChange={(v) => v !== value && onpick(v)} aria-label={label}>
        {#each options as o (o.value)}
          <DropdownMenu.RadioItem class="pi" value={o.value} data-v={o.value} disabled={o.disabled} closeOnSelect>
            {#snippet children({ checked })}<span class="ell bidi">{o.label}</span><span class="sp"></span>{#if checked}<Icon name="check" size={15} class="tick" />{/if}{/snippet}
          </DropdownMenu.RadioItem>
        {/each}
      </DropdownMenu.RadioGroup>
    </Pop>
  {/if}
</DropdownMenu.Root>

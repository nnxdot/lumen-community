<script lang="ts" module>
  export type Pick = { id: string; label: string; sub?: string; disabled?: boolean; icon?: string; iconCls?: string; agentId?: string };
</script>

<script lang="ts">
  // A setting that picks one of a few (the drawing of General, and of an agent's card on a phone): on a computer a
  // row with its label at the left and a menu key of one width at the right (the value, then a quieter word after it,
  // "now Claude Code"); on a phone and a Fold the row itself is the key, the value at its right with a chevron, and it
  // opens a sheet of the choices as the rest of the phone does (polish: "rows open a sheet").
  import type { Snippet } from 'svelte';
  import { DropdownMenu } from 'bits-ui';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import '../../ui/pick.css';
  import Menu from '../../ui/Menu.svelte';
  import AgentPic from '../../ui/AgentPic.svelte';
  import R9Sheet from './R9Sheet.svelte';

  let {
    label,
    help,
    value,
    quiet,
    lead,
    labelIcon,
    options,
    chosen,
    onPick,
    keyCls = '',
    rowCls = '',
    menuLabel,
    short,
  }: {
    label: string;
    help?: string;
    value: string;
    quiet?: string;
    lead?: Snippet;
    labelIcon?: Snippet;
    options: Pick[];
    chosen: string;
    onPick: (id: string) => void;
    keyCls?: string;
    rowCls?: string;
    menuLabel?: string;
    /** What a phone's row shows at its right where the computer's key says more ("Claude Code" for "First one that is
     *  ready, now Claude Code"). */
    short?: string;
  } = $props();
  const app = useApp();
  const touch = $derived(app.layout !== 'computer');
  let sheet = $state(false);
  function pick(id: string) {
    sheet = false;
    onPick(id);
  }
</script>

{#snippet opt(o: Pick)}
  {#if o.agentId}<AgentPic agentId={o.agentId} size={15} />{:else if o.icon}<Icon name={o.icon} size={15} class={o.iconCls} />{/if}
  {#if o.sub}<span class="pi2"><b>{o.label}</b><small>{o.sub}</small></span>{:else}<span class="ell">{o.label}</span>{/if}
{/snippet}

{#if touch}
  <button class="srow pkrow k {rowCls}" aria-haspopup="dialog" aria-label={(short ?? value) ? `${label}: ${short ?? value}` : undefined} onclick={() => (sheet = true)}>
    <span class="sl">{@render labelIcon?.()}{label}</span>
    <span class="pkv">{@render lead?.()}<span class="ell bidi">{short ?? value}</span><Icon name="chevron-right" size={16} /></span>
  </button>
  {#if sheet}
    <R9Sheet title={label} onClose={() => (sheet = false)}>
      <div class="pks" role="radiogroup" aria-label={label}>
        {#each options as o (o.id)}
          <button class="pko k" class:on={o.id === chosen} role="radio" aria-checked={o.id === chosen} aria-disabled={o.disabled} onclick={() => !o.disabled && pick(o.id)}>
            {@render opt(o)}<span class="sp"></span>{#if o.id === chosen}<Icon name="check" size={18} />{/if}
          </button>
        {/each}
      </div>
    </R9Sheet>
  {/if}
{:else}
  <div class="srow pkrow {rowCls}">
    <span class="sl">{@render labelIcon?.()}{label}{#if help}<small>{help}</small>{/if}</span>
    <Menu popCls="pickpop" label={menuLabel ?? label} cls="btn out k sel r9w {keyCls}" align="end">
      {#snippet button()}
        {@render lead?.()}<span class="ell"><span class="bidi">{value}</span>{#if quiet}<span class="pkq">{' '}{quiet}</span>{/if}</span><Icon name="chevron-down" size={14} />
      {/snippet}
      {#each options as o (o.id)}
        <DropdownMenu.Item class="pi{o.sub ? ' tall' : ''}" disabled={o.disabled} onSelect={() => pick(o.id)}>
          {@render opt(o)}<span class="sp"></span>{#if o.id === chosen}<Icon name="check" />{/if}
        </DropdownMenu.Item>
      {/each}
    </Menu>
  </div>
{/if}

<script lang="ts">
  // r22-reach (docs/REACH.md, drawing set-threads): Settings → Tools, under "Let threads use Lumen": "Reach your other
  // computers", one menu (Off, Asks first, Allowed; absent is Asks first, a cloud computer starts at Allowed), and
  // "Which computers", a menu of her other computers ticked on or off ("All 3"), with what she allowed "Always" so far,
  // each with a key to stop it. Every value is one menu at one height. On a phone the rows open sheets (PickRow).
  import { DropdownMenu } from 'bits-ui';
  import type { ReachMode } from '../protocol/types';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import Menu from '../ui/Menu.svelte';
  import PickRow from '../screens/settings/PickRow.svelte';
  import { WRC } from './words-reach-computers';
  import { WRS } from '../screens/settings/words-r23s-rest';
  import './reach-part.css';

  // Round 23 settings: `bare`, its rows inside Tools' "What threads may do" card rather than a card of their own.
  let { bare = false }: { bare?: boolean } = $props();
  const app = useApp();
  const mode = $derived<ReachMode>(app.settings?.threadsReach ?? 'ask');
  const others = $derived(app.machines.filter((m) => !m.self));
  const chosen = $derived(app.settings?.reachComputers);
  const isOn = (id: string) => !chosen || chosen.includes(id);
  const count = $derived(others.filter((m) => isOn(m.id)).length);
  const always = $derived(others.filter((m) => app.settings?.reachAlways?.includes(m.id)));
  const modeOpts = (['off', 'ask', 'allowed'] as const).map((id) => ({ id, label: WRC.mode[id][0], sub: WRC.mode[id][1] }));

  async function set(p: Record<string, unknown>) {
    try {
      await app.engine.call('settings.set', p);
    } catch (e) {
      app.fail(e);
    }
  }
  function toggle(id: string) {
    const now = others.filter((m) => isOn(m.id)).map((m) => m.id);
    const next = now.includes(id) ? now.filter((x) => x !== id) : [...now, id];
    // Every computer again is "all" (and stays all as she adds more).
    void set({ reachComputers: next.length === others.length ? [] : next });
  }
  const forget = (id: string) => set({ reachAlways: (app.settings?.reachAlways ?? []).filter((x) => x !== id) });
</script>

{#snippet which()}
  <Menu label={WRC.whichRow} cls="btn out k sel rpk rpw" align="end">
    {#snippet button()}<span class="ell">{count === others.length ? WRC.allN(others.length) : WRC.someN(count, others.length)}</span><Icon name="chevron-down" size={14} />{/snippet}
    {#each others as m (m.id)}
      <DropdownMenu.CheckboxItem class="pi" checked={isOn(m.id)} closeOnSelect={false} onCheckedChange={() => toggle(m.id)}>
        {#snippet children({ checked })}
          <Icon name={m.os === 'linux' ? 'server' : 'laptop'} size={15} /><span class="ell bidi">{m.name}</span><span class="rpdot" class:on={m.online} aria-hidden="true"></span><span class="sp"></span>{#if checked}<Icon name="check" size={15} />{/if}
        {/snippet}
      </DropdownMenu.CheckboxItem>
    {:else}
      <DropdownMenu.Item class="pi" disabled>{WRC.none}</DropdownMenu.Item>
    {/each}
  </Menu>
{/snippet}

{#if bare && app.layout === 'computer'}
  <!-- Round 23 settings (index.html "tools"): on a computer, one row with both menus: how far, and which computers. -->
  <div class="rpart rpbare rpone" data-reach={mode}>
    <div class="srow pkrow rprow">
      <span class="sl">{WRC.reachRow}<small>{WRS.reachLine}</small></span>
      <span class="rpks">
        <Menu label={WRC.reachRow} cls="btn out k sel rpk rpm" align="end">
          {#snippet button()}<span class="ell">{WRC.mode[mode][0]}</span><Icon name="chevron-down" size={14} />{/snippet}
          {#each modeOpts as o (o.id)}
            <DropdownMenu.Item class="pi tall" onSelect={() => set({ threadsReach: o.id })}><span class="pi2"><b>{o.label}</b><small>{o.sub}</small></span><span class="sp"></span>{#if o.id === mode}<Icon name="check" />{/if}</DropdownMenu.Item>
          {/each}
        </Menu>
        {#if mode !== 'off'}{@render which()}{/if}
      </span>
    </div>
    {#if mode !== 'off' && always.length}
      <div class="rpalw">
        <span class="rpalh">{WRC.alwaysHead}</span>
        {#each always as m (m.id)}
          <span class="pchip rpchip"><Icon name="laptop" size={12} /><span class="ell bidi">{m.name}</span><button class="ib sm k rpx" aria-label={WRC.forgetAlways(m.name)} data-tip={WRC.forgetAlways(m.name)} onclick={() => forget(m.id)}><Icon name="x" size={12} /></button></span>
        {/each}
      </div>
    {/if}
  </div>
{:else}
<div class="rpart" class:card={!bare} class:rpbare={bare} data-reach={mode}>
  <PickRow label={WRC.reachRow} help={WRC.reachHelp} value={WRC.mode[mode][0]} options={modeOpts} chosen={mode} onPick={(id) => set({ threadsReach: id })} keyCls="rpk rpw" rowCls="rprow" />
  {#if mode !== 'off'}
    <div class="srow pkrow rprow">
      <span class="sl">{WRC.whichRow}<small>{always.length ? WRC.alwaysHead : others.length ? WRC.alwaysNone : WRC.none}</small></span>
      {@render which()}
    </div>
    {#if always.length}
      <div class="rpalw">
        {#each always as m (m.id)}
          <span class="pchip rpchip"><Icon name="laptop" size={12} /><span class="ell bidi">{m.name}</span><button class="ib sm k rpx" aria-label={WRC.forgetAlways(m.name)} data-tip={WRC.forgetAlways(m.name)} onclick={() => forget(m.id)}><Icon name="x" size={12} /></button></span>
        {/each}
      </div>
    {/if}
  {/if}
</div>
{/if}

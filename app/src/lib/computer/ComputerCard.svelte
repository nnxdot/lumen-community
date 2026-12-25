<script lang="ts">
  // r27-computer (item 76, drawing 14-computer-use.html "Settings, Tools: Use this computer"): one card. Its switch
  // (off on every computer until she turns it on there), what each access level means for it, her own lower level and
  // Always ask (Sam's MUST: it differs only where she says so), the apps never used with Add an app, the apps she
  // allowed always from a request, the password line, and this computer's own two permissions with their real state.
  // Every value is the engine's (`computer.get`, kept by the `computer` event).
  import { DropdownMenu } from 'bits-ui';
  import type { Access, PermState } from '../protocol/types';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import Menu from '../ui/Menu.svelte';
  import PickRow from '../screens/settings/PickRow.svelte';
  import { cu, follow, LEVELS, set } from './store.svelte';
  import { WCU } from './words-r27-computer';
  import { W28CU } from './words-r28-computer';
  import './computer.css';

  const app = useApp();
  $effect(() => follow(app));
  const s = $derived(cu.state);
  const on = $derived(!!s?.use.on);
  const computer = $derived(app.machineName || app.machines.find((m) => m.self)?.name || '');
  const touch = $derived(app.layout !== 'computer');
  // A phone or another device can stop it, lower it and change its lists, but it is turned on only on the computer.
  const away = $derived(app.client);
  let adding = $state(false);
  let name = $state('');
  let field = $state<HTMLInputElement | null>(null);
  $effect(() => {
    if (adding) field?.focus();
  });

  async function toggle() {
    const next = !on;
    if (await set(app, { on: next })) app.say(next ? WCU.turnedOn(computer) : WCU.turnedOff(computer));
  }
  const capOpts = $derived([
    { id: '', label: WCU.capOwn, sub: WCU.capOwnSub },
    ...(['auto', 'acceptEdits', 'plan'] as Access[]).map((a) => ({ id: a, label: WCU.capAt(a), sub: WCU.means[a] })),
  ]);
  const cap = $derived(s?.use.level ?? '');
  const capWord = $derived(cap ? WCU.capAt(cap as Access) : WCU.capOwn);
  function addNever() {
    const n = name.trim();
    if (!n || !s) return;
    adding = false;
    name = '';
    if (s.use.never.some((x) => x.name.toLowerCase() === n.toLowerCase())) return;
    void set(app, { never: [...s.use.never, { name: n }] });
  }
  const dropNever = (n: string) => s && void set(app, { never: s.use.never.filter((x) => x.name !== n) });
  const dropAlways = (n: string) => s && void set(app, { alwaysApps: (s.use.alwaysApps ?? []).filter((x) => x !== n) });
  const permWord = (p: PermState) => (p === 'allowed' ? WCU.allowed : WCU.notYet);
  // r28-computer (item 117): the app the computer asks for (Cua Driver runs inside Lumen, in its name), and whether a
  // permission is still to give.
  const asks = $derived(s?.perms.asksAs || 'Lumen');
  const owed = $derived(!!s && (s.perms.accessibility === 'notYet' || s.perms.screen === 'notYet'));
  const limit = $derived(s?.driver.limit && s.driver.limit in W28CU.limit ? W28CU.limit[s.driver.limit] : '');
  async function openPerm(which: 'accessibility' | 'screen') {
    try {
      await app.engine.call('computer.perm', { which });
    } catch (e) {
      app.fail(e);
    }
  }
</script>

{#if s}
  <div class="card cucard" data-on={on}>
    <button class="cuhead sw k" role="switch" aria-checked={on} disabled={away && !on} onclick={toggle}>
      <span class="cuic" aria-hidden="true"><Icon name="square-mouse-pointer" size={18} /></span>
      <span class="cut"><b>{WCU.title}</b><small class="ell bidi">{computer}</small></span>
      <span class="bx" class:on>{#if on}<Icon name="check" size={10} />{/if}</span>
    </button>
    <p class="culine">{WCU.line}</p>
    {#if away && !on}<p class="cunote" role="status"><Icon name="info" size={14} />{WCU.onlyThere(computer)}</p>{/if}

    {#if on}
      {#if !s.driver.present}<p class="cunote" role="status"><Icon name="info" size={14} />{WCU.noDriver}</p>{/if}
      {#if s.driver.present && limit}<p class="cunote culimit" role="status" data-limit={s.driver.limit}><Icon name="info" size={14} />{limit}</p>{/if}
      <h5 class="cusec">{WCU.levelsHead}</h5>
      <div class="culvs">
        {#each LEVELS as a (a)}
          <div class="culv" data-level={a}><span class="culvn">{WCU.level(a)}</span><span class="culvv">{WCU.means[a]}</span></div>
        {/each}
      </div>
      <div class="cucap">
        {#if touch}
          <PickRow label={WCU.capRow} help={WCU.capHelp} value={capWord} options={capOpts} chosen={cap} onPick={(id) => void set(app, { level: id as Access | '' })} rowCls="curow" />
        {:else}
          <div class="srow pkrow curow">
            <span class="sl">{WCU.capRow}<small>{WCU.capHelp}</small></span>
            <Menu label={WCU.capRow} cls="btn out k sel cupk" align="end">
              {#snippet button()}<span class="ell">{capWord}</span><Icon name="chevron-down" size={14} />{/snippet}
              {#each capOpts as o (o.id)}
                <DropdownMenu.Item class="pi tall" onSelect={() => void set(app, { level: o.id as Access | '' })}><span class="pi2"><b>{o.label}</b><small>{o.sub}</small></span><span class="sp"></span>{#if o.id === cap}<Icon name="check" />{/if}</DropdownMenu.Item>
              {/each}
            </Menu>
          </div>
        {/if}
        <button class="srow sw k curow cusw" role="switch" aria-checked={!!s.use.alwaysAsk} onclick={() => void set(app, { alwaysAsk: !s.use.alwaysAsk })}>
          <span class="sl">{WCU.alwaysAsk}<small>{WCU.alwaysAskLine}</small></span>
          <span class="bx" class:on={!!s.use.alwaysAsk}>{#if s.use.alwaysAsk}<Icon name="check" size={10} />{/if}</span>
        </button>
      </div>

      <h5 class="cusec">{WCU.neverHead}</h5>
      <div class="cuchips">
        {#each s.use.never as n (n.name)}
          <span class="cuchip"><span class="cuai" aria-hidden="true"><Icon name="app-window" size={12} /></span><span class="ell bidi">{n.name}</span><button class="ib sm k cux" aria-label={WCU.removeNever(n.name)} data-tip={WCU.removeNever(n.name)} onclick={() => dropNever(n.name)}><Icon name="x" size={11} /></button></span>
        {/each}
        {#if adding}
          <form class="cuchip cuadd cuform" onsubmit={(e) => { e.preventDefault(); addNever(); }}>
            <input bind:this={field} bind:value={name} placeholder={WCU.addPlace} aria-label={WCU.addPlace} maxlength="120" onkeydown={(e) => { if (e.key === 'Escape') { adding = false; name = ''; } }} onblur={() => { if (!name.trim()) adding = false; }} />
            <button class="ib sm k cux" type="submit" aria-label={WCU.add} data-tip={WCU.add}><Icon name="check" size={12} /></button>
          </form>
        {:else}
          <button class="cuchip cuadd k" onclick={() => (adding = true)}><Icon name="plus" size={12} />{WCU.addApp}</button>
        {/if}
      </div>
      {#if s.use.alwaysApps?.length}
        <h5 class="cusec">{WCU.alwaysHead}</h5>
        <div class="cuchips">
          {#each s.use.alwaysApps as a (a)}
            <span class="cuchip"><span class="cuai ok" aria-hidden="true"><Icon name="app-window" size={12} /></span><span class="ell bidi">{a}</span><button class="ib sm k cux" aria-label={WCU.removeAlways(a)} data-tip={WCU.removeAlways(a)} onclick={() => dropAlways(a)}><Icon name="x" size={11} /></button></span>
          {/each}
        </div>
      {/if}
      <div class="cufixed"><span class="cufi" aria-hidden="true"><Icon name="lock" size={16} /></span><span>{WCU.password}</span></div>

      {#if s.perms.accessibility !== 'notNeeded' || s.perms.screen !== 'notNeeded'}
        <h5 class="cusec">{W28CU.permsHead(computer, asks)}</h5>
        <div class="cuperms">
          {#each [{ k: 'accessibility' as const, a: WCU.control, b: WCU.controlWhat, p: s.perms.accessibility }, { k: 'screen' as const, a: WCU.see, b: WCU.seeWhat, p: s.perms.screen }] as r (r.k)}
            <div class="cupr" data-perm={r.k} data-state={r.p}>
              <span class="cuprn">{r.a} <small>{r.b}</small></span>
              <span class="sp"></span>
              {#if r.p === 'allowed'}
                <span class="cuok"><Icon name="check" size={13} />{permWord(r.p)}</span>
              {:else}
                <span class="cunyet">{permWord(r.p)}</span>
                {#if !away}<button class="btn out sm k" onclick={() => openPerm(r.k)}>{WCU.openSettings}</button>{/if}
              {/if}
            </div>
          {/each}
        </div>
        {#if !asks.startsWith('Lumen')}<p class="cunote cuasks" role="status"><Icon name="info" size={14} />{W28CU.permsOther(asks)}</p>{/if}
        {#if owed && !away}<p class="cunote cuhow"><Icon name="info" size={14} />{W28CU.permsHow(asks)}</p>{/if}
      {/if}
    {/if}
  </div>
{/if}

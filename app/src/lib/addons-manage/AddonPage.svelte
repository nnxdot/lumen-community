<script lang="ts">
  // Round 19, lane addons-manage (ADDONS.md §8): an add-on's page, a page inside Settings (SetPage) on a computer and a
  // sheet on a phone and the Fold. A held update first (what it adds; the old version keeps running until she allows
  // it, §1.8); on or off for every device and for each device; what it adds on each device, each part on or off with
  // why; its permissions, granted with Revoke and asked with Grant, one at a time (§1.7: never a key that grants them
  // all); its secrets, typed and never shown again (§1.5); about it and its credits; Export and Remove.
  import { sharing, channel } from '../addons/screens/store.svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import SetPage from '../screens/settings/SetPage.svelte';
  import SetAsk from '../screens/settings/SetAsk.svelte';
  import { getShell } from '../shell/index';
  import { addonsOf, withOne } from './store.svelte';
  import type { AddonInfo, PermissionKey } from './standin';
  import { addWords, deviceWords, ORIGIN, partsByDevice, partWords, WAD } from './words';
  import Perms from './Perms.svelte';
  import SecretRow from './SecretRow.svelte';
  import { W } from '../words';
  import './addons.css';
  import '../fleet/layout.css';
  import { builtIn } from './builtin';
  import { WB } from '../words-r26-boat';

  let { addon: a, onClose }: { addon: AddonInfo; onClose: () => void } = $props();
  const app = useApp();
  const st = addonsOf(app);
  const lead = $derived([ORIGIN[a.origin].label, WAD.version(a.version), a.author ? WAD.by(a.author) : ''].filter(Boolean).join(' · '));
  const groups = $derived(partsByDevice(a.parts));
  const devices = $derived(Object.entries(a.devices ?? {}).map(([id, d]) => [id, d.on] as [string, boolean]));
  const devName = (id: string) => (id === st.device ? WAD.thisDevice : (a.devices?.[id]?.name || app.remote?.devices.find((d) => d.id === id)?.name || WAD.otherDevice));
  let removeOpen = $state(false);

  async function run(f: () => Promise<unknown>, said?: string) {
    try {
      await f();
      if (said) app.say(said);
    } catch (e) {
      app.fail(e);
    }
  }
  const grant = (k: PermissionKey, title: string) => run(() => st.allow(a.id, a.version, withOne(a.granted, a.asked, k)), WAD.granted1(title, a.name));
  const revoke = (k: PermissionKey, title: string) => run(() => st.revoke(a.id, k), WAD.revoked1(title, a.name));
  // The engine intersects existing permissions with the new manifest. New ones need a separate grant.
  const allowUpdate = () => a.held && run(() => st.allow(a.id, a.held!.version, {}), WAD.heldAllowed(a.name, a.held.version));
  async function exportIt() {
    try {
      const r = await st.exportFile(a.id);
      const name = `${a.id}.lumen-addon`;
      if (await (await getShell()).saveFile(name, JSON.stringify(r.file, null, 2), 'application/json')) app.say(WAD.exported(name));
    } catch (e) {
      app.fail(e);
    }
  }
  /** Amendment 2.3: an add-on with a look asks whether its themes go too; they stay unless she ticks it. */
  const looks = $derived(a.parts.some((p) => p.kind === 'look'));
  let dropLooks = $state(false);
  async function remove() {
    removeOpen = false;
    await run(() => st.remove(a.id, !dropLooks), WAD.removed(a.name));
    onClose();
  }
  let permissionHeading = $state<HTMLElement>();
  let secretHeading = $state<HTMLElement>();
  function jump(target?: HTMLElement) {
    target?.focus({ preventScroll: true });
    target?.scrollIntoView({ block: 'start', inline: 'nearest' });
  }
  const secrets = $derived(a.granted.secrets ?? []);
</script>

<SetPage title={a.name} {lead} cls="adm-page" dlg="dialog adm-dlg sett" scrollDialog {onClose}>
  <div class="adm adm-pg" data-addon={a.id}>
    <div class="adm-jump">
      <button class="btn out k" onclick={() => jump(permissionHeading)}><Icon name="shield" size={15} />{WAD.permsHead}</button>
      {#if secrets.length}<button class="btn out k" onclick={() => jump(secretHeading)}><Icon name="key-round" size={15} />{WAD.secretsHead}</button>{/if}
    </div>
    {#if a.description}<p class="adm-desc bidi">{a.description}</p>{/if}
    {#if a.origin === 'imported'}<p class="snote out adm-note"><Icon name="shield" size={14} />{ORIGIN.imported.line}</p>{/if}

    {#if app.has('addon-manage') && !builtIn(a)}
      <section class="lx">
        <label class="lx-caption" for="addon-scope">Active project · {app.machineName || app.machines.find(m => m.self)?.name || 'This computer'}</label>
        <select id="addon-scope" class="lx-input" value={a.project??''} onchange={e=>{
          const project=e.currentTarget.value;
          void run(()=>st.manage(a,{project}),'Project updated');
        }}>
          <option value="">All projects</option>
          {#each app.projects.filter(p=>!p.machineId||app.machine(p.machineId)?.self) as p}<option value={p.id}>{p.name}</option>{/each}
        </select>
        <small>Limits visibility, thread access and logic triggers. Review file and network grants separately.</small>
        {#if a.granted.logic && a.enabled}
          <details>
            <summary class="lx-caption">Share events with other add-ons</summary>
            <p>Forward {a.name}’s screen messages to the selected add-ons’ open screens until disconnect. These can include private data. Only share with add-ons you trust.</p>
            {#each st.list.filter(d=>d.enabled && d.id!==a.id && d.project===a.project && d.parts.some(p=>p.kind==='card'||p.kind==='pane')) as dest (dest.id)}
              {@const key=channel(a,dest)}
              <label class="lx-row"><input type="checkbox" checked={sharing.has(key)} onchange={e=>{if(e.currentTarget.checked)sharing.add(key);else sharing.delete(key)}}/> {dest.name} · {dest.id}</label>
            {:else}<small>No enabled screens with the same project scope.</small>{/each}
          </details>
        {/if}
        {#if Object.keys(a.history??{}).length}
          <details><summary class="lx-caption">Version history</summary>
            {#each Object.entries(a.history??{}) as [hash,v]}
              <div class="lx-bar">v{v} · {hash.slice(0,8)}<button class="lx-link k" onclick={()=>run(()=>st.manage(a,{restore:hash}),'Restore requested')}>Restore</button></div>
            {/each}
          </details>
        {/if}
      </section>
    {/if}
    {#if a.held}
      <div class="adm-held-box" role="group" aria-label={WAD.heldHead(a.held.version)}>
        <div class="adm-held-h"><Icon name="circle-alert" size={15} /><b>{WAD.heldHead(a.held.version)}</b></div>
        <p>{WAD.heldLine} New access stays off until you grant it below.</p>
        <h5 class="adp-h">{WAD.heldAdds}</h5>
        <ul class="adm-adds">
          {#each a.held.adds as x (x)}
            {@const [t, ...rest] = addWords(x, a.held.asked, a.name).split(': ')}
            <li class="bidi"><b>{t}</b>{#if rest.length}<span>{rest.join(': ')}</span>{/if}</li>
          {/each}
        </ul>
        <div class="adm-keys"><button class="btn pri k adm-allow-update" onclick={allowUpdate}>{WAD.heldAllow}</button></div>
      </div>
    {/if}

    <h4 class="hd">{WAD.devicesHead}</h4>
    <div class="card">
      <button class="fl sw k adm-every" role="switch" aria-checked={a.enabled} onclick={() => run(() => st.enable(a.id, !a.enabled), a.enabled ? WAD.turnedOff(a.name) : WAD.turnedOn(a.name))}>
        <span class="bx" class:on={a.enabled}>{#if a.enabled}<Icon name="check" size={10} />{/if}</span>
        <span class="swt"><b>{WAD.onEvery}</b><span>{WAD.onEveryLine}</span></span>
      </button>
      {#each devices as [id, on] (id)}
        <button class="fl sw k adm-dev" role="switch" aria-checked={a.enabled && on} aria-disabled={!a.enabled} data-device={id} onclick={() => a.enabled && run(() => st.enable(a.id, !on, id))}>
          <span class="bx" class:on={a.enabled && on}>{#if a.enabled && on}<Icon name="check" size={10} />{/if}</span>
          <span class="swt"><b class="bidi">{devName(id)}</b></span>
        </button>
      {/each}
    </div>

    <h4 class="hd">{WAD.whatHead}</h4>
    <div class="card adm-parts">
      {#each groups as g (g.device)}
        <div class="adm-dg" data-device={g.device}>
          <span class="adm-dl">{deviceWords(g.device)}</span>
          <ul class="adm-pl">
            {#each g.parts as p (p.id)}
              <li class:adm-poff={!p.active} data-part={p.id}>
                <span class="bidi">{partWords(p)}</span>
                {#if !p.active}<span class="adm-why">{WAD.inactive}{p.why ? `: ${p.why}` : ''}</span>{/if}
              </li>
            {/each}
          </ul>
        </div>
      {:else}
        <p class="adm-none-here">{WAD.noneHere}</p>
      {/each}
    </div>

    <h4 class="hd" tabindex="-1" bind:this={permissionHeading}>{WAD.permsHead}</h4>
    <div class="card adm-perms">
      <p class="adm-logic"><Icon name={a.logic || a.asked?.logic ? 'terminal' : 'eye'} size={14} />{a.logic || a.asked?.logic ? WAD.logicLine : WAD.noLogic}</p>
      <Perms asked={a.asked} granted={a.granted} name={a.name} mode="grant" onGrant={grant} onRevoke={revoke} />
    </div>

    {#if secrets.length}
      <h4 class="hd" tabindex="-1" bind:this={secretHeading}>{WAD.secretsHead}</h4>
      <div class="card adm-secrets">
        <p class="snote adm-sline">{WAD.secretsLine}</p>
        {#each secrets as s (s)}<SecretRow addon={a} name={s} />{/each}
      </div>
    {/if}

    <h4 class="hd">{WAD.aboutHead}</h4>
    <div class="card">
      {#if a.author}<div class="srow"><span class="sl">{WAD.author}</span><span class="bidi">{a.author}</span></div>{/if}
      <div class="srow"><span class="sl">{WAD.versionL}</span><span class="mono">{a.version}</span></div>
      {#if a.licence}<div class="srow"><span class="sl">{WAD.licence}</span><span class="mono">{a.licence}</span></div>{/if}
      {#if a.credits?.length}
        <div class="srow adm-credits"><span class="sl">{WAD.creditsHead}</span>
          <ul>{#each a.credits as c (c.for + c.name)}<li class="bidi"><b>{c.name}</b>{#if c.author}{' · '}{c.author}{/if}{#if c.licence}<span class="mono adm-lic">{c.licence}</span>{/if}</li>{/each}</ul>
        </div>
      {/if}
    </div>

    {#if builtIn(a)}
      <!-- Round 26, lane boat: a built-in add-on is turned off above, never removed or exported. -->
      <p class="snote out adm-builtin">{WB.builtInLine}</p>
    {:else}
      <div class="adm-foot">
        <button class="btn out k adm-export" onclick={exportIt}><Icon name="download" size={15} />{WAD.exportKey}</button>
        <button class="btn danger k adm-remove" onclick={() => (removeOpen = true)}><Icon name="minus" size={15} />{WAD.removeKey}</button>
      </div>
      <p class="snote out">{WAD.exportLine}</p>
    {/if}
  </div>
</SetPage>
{#if removeOpen && looks}
  <SetPage title={WAD.removeAsk(a.name)} cls="spask adm-remask" dlg="dialog adm-dlg sett" onClose={() => (removeOpen = false)}>
    <p class="spaskt">{WAD.removeText}</p>
    <button type="button" class="fl sw k adm-droplooks" role="checkbox" aria-checked={dropLooks} onclick={() => (dropLooks = !dropLooks)}>
      <span class="adp-tick"><span class="bx" class:on={dropLooks}>{#if dropLooks}<Icon name="check" size={10} />{/if}</span></span>
      <span class="swt"><b>{WAD.keepLooksAsk}</b><span>{WAD.keepLooksLine}</span></span>
    </button>
    <div class="adm-foot spkeys">
      <button type="button" class="btn out k" onclick={() => (removeOpen = false)}>{W.cancel}</button>
      <button type="button" class="btn danger k adm-remove-yes" onclick={remove}>{WAD.removeKey}</button>
    </div>
  </SetPage>
{:else}
  <SetAsk bind:open={removeOpen} title={WAD.removeAsk(a.name)} text={WAD.removeText} yes={WAD.removeKey} kind="danger" onYes={remove} />
{/if}

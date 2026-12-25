<script lang="ts">
  // Round 19, lane addons-manage (ADDONS.md §8): Settings → Add-ons. Her add-ons, each a row with its icon, name, where
  // it came from, what waits on her, and a switch for this device; a row opens its page (AddonPage). Then Import a
  // file, and Lumen's examples, each with Add (which opens the same install page an agent's add-on gets in a thread).
  // A guest sees none of it (ADDONS.md §1.6): the engine answers a guest with none, and this part says why.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { addonsOf } from './store.svelte';
  import type { AddonInfo } from './standin';
  import { ORIGIN, WAD, LOGIC_KINDS } from './words';
  import { iconOf } from './icon';
  import { readFile } from './file';
  import AddonPage from './AddonPage.svelte';
  import InstallPage from './InstallPage.svelte';
  import './addons.css';
  import { boatOf } from '../boat/store.svelte';
  import { WB } from '../words-r26-boat';
  import { builtIn } from './builtin';

  const app = useApp();
  const st = addonsOf(app);
  $effect(() => st.hold());
  const guest = $derived(!!app.guest);

  let openId = $state<string | null>(null);
  const opened = $derived(openId ? st.get(openId) : undefined);
  /** The install page: an example to add, or a file to import. */
  let installing = $state<{ addon: AddonInfo; file?: unknown; example?: boolean } | null>(null);
  let problems = $state<string[]>([]);
  let fileEl = $state<HTMLInputElement | null>(null);

  async function toggle(a: AddonInfo) {
    const on = !st.onHere(a);
    try {
      // On this device alone; an add-on off as a whole goes on as a whole.
      if (on && !a.enabled) await st.enable(a.id, true);
      else await st.enable(a.id, on, st.device ?? undefined);
      app.say(on ? WAD.turnedOn(a.name) : WAD.turnedOff(a.name));
    } catch (e) {
      app.fail(e);
    }
  }
  async function picked(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const f = input.files?.[0];
    input.value = '';
    if (!f) return;
    problems = [];
    const r = await readFile(f, st.list.length);
    if ('problems' in r) return void (problems = r.problems);
    try {
      const c = await st.check(r.file.manifest, r.file.files);
      if (!c.ok) return void (problems = c.problems.map((p) => (p.field ? `${p.field}: ${p.problem}` : p.problem)));
    } catch (er) {
      return void (problems = [er instanceof Error ? er.message : String(er)]);
    }
    installing = { addon: r.preview, file: r.file };
  }
  const screensOnly = (a: AddonInfo) => a.origin === 'imported' && a.parts.some((p) => LOGIC_KINDS.includes(p.kind) && !p.active);
  // Round 26, lane boat: the built-in add-on (Boat sandboxes) says so, and says when boat isn't on the computer.
  const boat = boatOf(app);
  $effect(() => (st.list.some(builtIn) ? boat.hold() : undefined));
</script>

<div class="adm">
  {#if guest}
    <p class="snote out adm-guest" role="status"><Icon name="lock" size={14} />{WAD.guest}</p>
  {:else}
    <div class="hdr adm-h">
      <h4 class="hd">{WAD.yours}</h4>
      <button class="btn out k adm-import" onclick={() => fileEl?.click()}><Icon name="file-plus" size={15} />{WAD.importKey}</button>
      <input bind:this={fileEl} class="sr" type="file" accept=".lumen-addon,application/json" tabindex="-1" aria-hidden="true" onchange={picked} />
    </div>
    {#if problems.length}
      <div class="adm-problems" role="alert">
        <p>{WAD.importBad(problems.length)}</p>
        <ul>{#each problems as p, i (i)}<li class="bidi">{p}</li>{/each}</ul>
      </div>
    {/if}
    {#if st.list.length}
      <div class="adm-list">
        {#each st.list as a (a.id)}
          {@const here = st.onHere(a)}
          <div class="card fl adm-row" class:off={!here} data-id={a.id}>
            <button class="adm-open k" aria-label={WAD.open(a.name)} onclick={() => (openId = a.id)}>
              <span class="adm-ic" aria-hidden="true"><Icon name={iconOf(a.icon)} size={16} /></span>
              <span class="pn">
                <b class="ell bidi">{a.name} · v{a.version}</b><span class="ell">{app.machineName} · {a.project ? app.project(a.project)?.name ?? "Unavailable project" : "All projects"}</span>
                <span class="ell bidi">{a.description ?? ''}</span>
                <span class="pchips">
                  <span class="pchip adm-origin" data-origin={a.origin}>{builtIn(a) ? WB.builtIn : ORIGIN[a.origin].label}</span>
                  {#if builtIn(a) && boat.s && !boat.s.found}<span class="pchip adm-offc" data-tip={WB.notFound}>{WB.notHere}</span>{/if}
                  {#if a.held}<span class="pchip adm-held"><Icon name="circle-alert" size={12} />{WAD.updateWaits}</span>{/if}
                  {#if screensOnly(a)}<span class="pchip">{WAD.screensOnly}</span>{/if}
                  {#if !here}<span class="pchip adm-offc">{a.enabled ? WAD.offHere : WAD.off}</span>{/if}
                </span>
              </span>
              <Icon name="chevron-right" size={16} class="dim" />
            </button>
            <button class="tlsw sw k adm-sw" role="switch" aria-checked={here} aria-label={WAD.onHere(a.name)} onclick={() => toggle(a)}><span class="bx" class:on={here}>{#if here}<Icon name="check" size={10} />{/if}</span></button>
          </div>
        {/each}
      </div>
    {:else if st.read}
      <div class="card fl adm-none">
        <span class="adm-ic" aria-hidden="true"><Icon name="layers" size={18} /></span>
        <span class="pn"><b>{WAD.none}</b><span>{WAD.noneLine}</span></span>
      </div>
    {/if}

    {#if st.examples.length}
      <h4 class="hd adm-exh">{WAD.examples}</h4>
      <p class="snote out">{WAD.examplesLine}</p>
      <div class="adm-list adm-ex">
        {#each st.examples as e (e.id)}
          <div class="card fl adm-row" data-example={e.id}>
            <span class="adm-ic" aria-hidden="true"><Icon name={iconOf(e.icon)} size={16} /></span>
            <span class="pn"><b class="ell bidi">{e.name}</b><span class="adm-wrap bidi">{e.description ?? ''}</span></span>
            {#if st.has(e.id)}
              <span class="adm-added"><Icon name="check" size={14} />{WAD.added}</span>
            {:else}
              <button class="btn out sm k" aria-label="{WAD.addKey} {e.name}" onclick={() => (installing = { addon: e, example: true })}>{WAD.addKey}</button>
            {/if}
          </div>
        {/each}
      </div>
    {/if}
  {/if}
</div>

{#if opened}
  {#key opened.id}<AddonPage addon={opened} onClose={() => (openId = null)} />{/key}
{/if}
{#if installing}
  <InstallPage addon={installing.addon} file={installing.file} example={installing.example} onClose={() => (installing = null)} />
{/if}

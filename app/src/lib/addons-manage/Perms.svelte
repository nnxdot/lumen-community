<script lang="ts">
  // Round 19, lane addons-manage: an add-on's permissions in plain words (words.ts `grantLines`), the same on the install
  // card, the import page and its page. Three ways to draw them: `read` (a list only), `tick` (the install card: each
  // permission a tick box, all ticked, Allow grants what is ticked) and `grant` (its page: what is granted, with Revoke,
  // then what it asks for and doesn't have, each with its own Grant; never a key that grants them all).
  import Icon from '../ui/Icon.svelte';
  import type { Permissions, PermissionKey } from './standin';
  import type { Tick } from './store.svelte';
  import { grantLines, hostWords, notGranted, WAD, type GrantLine } from './words';

  let {
    asked,
    granted = {},
    name,
    mode = 'read',
    keep = $bindable(new Set<Tick>()),
    onGrant,
    onRevoke,
  }: {
    asked: Permissions;
    granted?: Permissions;
    name: string;
    mode?: 'read' | 'tick' | 'grant';
    keep?: Set<Tick>;
    onGrant?: (k: PermissionKey, title: string) => void;
    onRevoke?: (k: PermissionKey, title: string) => void;
  } = $props();

  /** The lines of one key together (files may be two: read and change). */
  function byKey(lines: GrantLine[]) {
    const out: { key: PermissionKey; lines: GrantLine[] }[] = [];
    for (const l of lines) {
      const g = out.find((x) => x.key === l.key);
      if (g) g.lines.push(l);
      else out.push({ key: l.key, lines: [l] });
    }
    return out;
  }
  const all = $derived(byKey(grantLines(asked, name)));
  const has = $derived(byKey(grantLines(granted, name)));
  const missing = $derived(new Set(notGranted(asked, granted)));
  const toGrant = $derived(all.filter((g) => missing.has(g.key)));
  /** The single ticks under a permission (Amendment 2.2): each host, project path or secret; none for the others. */
  function items(k: PermissionKey): { tick: Tick; label: string; mono?: boolean }[] {
    if (k === 'net') return (asked.net ?? []).map((h) => ({ tick: `net:${h}`, label: hostWords(h), mono: !h.startsWith('*.') }));
    if (k === 'secrets') return (asked.secrets ?? []).map((s) => ({ tick: `secrets:${s}`, label: s, mono: true }));
    if (k === 'files') return (asked.files ?? []).map((f, i) => ({ tick: `files:${i}`, label: `${f.mode === 'write' ? WAD.fileChange : WAD.fileRead} ${f.path} ${WAD.fileIn} ${f.project === '*' ? WAD.everyProject : f.project}` }));
    return [];
  }
  const own = (k: PermissionKey) => items(k).map((x) => x.tick);
  /** A permission's own tick: on when any of its items is (or itself, for one with none). */
  const on = (k: PermissionKey) => (own(k).length ? own(k).some((t) => keep.has(t)) : keep.has(k));
  function flip(k: PermissionKey) {
    const s = new Set(keep);
    const ts = own(k).length ? own(k) : [k];
    const to = !on(k);
    for (const t of ts) {
      if (to) s.add(t);
      else s.delete(t);
    }
    keep = s;
  }
  function flipOne(t: Tick) {
    const s = new Set(keep);
    if (s.has(t)) s.delete(t);
    else s.add(t);
    keep = s;
  }
</script>

{#snippet lines(g: { key: PermissionKey; lines: GrantLine[] })}
  <span class="adp-t">
    {#each g.lines as l (l.title)}<b class:adp-strong={l.strong}>{l.title}</b><span>{l.text}</span>{/each}
  </span>
{/snippet}

{#if !all.length}
  <p class="adp-none">{WAD.permsNone}</p>
{:else if mode === 'tick'}
  <ul class="adp" role="list">
    {#each all as g (g.key)}
      {@const subs = items(g.key)}
      <li class="adp-row" data-perm={g.key}>
        <button type="button" class="adp-tick sw k" role="checkbox" aria-checked={on(g.key)} aria-label={g.lines.map((l) => l.title).join(', ')} onclick={() => flip(g.key)}>
          <span class="bx" class:on={on(g.key)}>{#if on(g.key)}<Icon name="check" size={10} />{/if}</span>
        </button>
        <span class="adp-t2">
          {@render lines(g)}
          {#if subs.length > 1}
            <ul class="adp-subs" role="list">
              {#each subs as x (x.tick)}
                <li data-tick={x.tick}>
                  <button type="button" class="adp-tick sw k" role="checkbox" aria-checked={keep.has(x.tick)} aria-label={x.label} onclick={() => flipOne(x.tick)}>
                    <span class="bx" class:on={keep.has(x.tick)}>{#if keep.has(x.tick)}<Icon name="check" size={10} />{/if}</span>
                  </button>
                  <span class="bidi" class:mono={x.mono}>{x.label}</span>
                </li>
              {/each}
            </ul>
          {/if}
        </span>
      </li>
    {/each}
  </ul>
{:else if mode === 'grant'}
  {#if has.length}
    <h5 class="adp-h">{WAD.granted}</h5>
    <ul class="adp" role="list">
      {#each has as g (g.key)}
        <li class="adp-row" data-perm={g.key} data-state="granted">
          <Icon name="check" size={15} class="adp-ok" />
          {@render lines(g)}
          <button type="button" class="btn out sm k adp-key" aria-label={WAD.revokeName(g.lines[0].title)} onclick={() => onRevoke?.(g.key, g.lines[0].title)}>{WAD.revoke}</button>
        </li>
      {/each}
    </ul>
  {/if}
  {#if toGrant.length}
    <h5 class="adp-h">{WAD.asked}</h5>
    <ul class="adp" role="list">
      {#each toGrant as g (g.key)}
        <li class="adp-row" data-perm={g.key} data-state="asked">
          <Icon name="circle-dashed" size={15} class="adp-off" />
          {@render lines(g)}
          <button type="button" class="btn out sm k adp-key" aria-label={WAD.grantName(g.lines[0].title)} onclick={() => onGrant?.(g.key, g.lines[0].title)}>{WAD.grant}</button>
        </li>
      {/each}
    </ul>
  {/if}
{:else}
  <ul class="adp" role="list">
    {#each all as g (g.key)}
      <li class="adp-row" data-perm={g.key}>
        <Icon name="circle-dashed" size={15} class="adp-off" />
        {@render lines(g)}
      </li>
    {/each}
  </ul>
{/if}

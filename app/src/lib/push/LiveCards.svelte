<script lang="ts">
  // On a phone, in Settings, Notifications (docs/LIVE.md, round 23): "Live cards", on by default, and what a locked
  // screen shows of them. Both are the shell's (kept beside the pairing, read by the card even with the app closed);
  // turning them off also tells the computers to stop sending live cards by push.
  import { getShell } from '../shell/index';
  import type { LiveCardsPrefs, Shell } from '../shell/types';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { WLC, type LiveLock } from '../words-live';
  import './push.css';

  const app = useApp();
  const LOCKS: LiveLock[] = ['all', 'project', 'none'];
  let shell = $state.raw<Shell | null>(null);
  let p = $state.raw<LiveCardsPrefs | null>(null);

  $effect(() => {
    void getShell().then(async (sh) => {
      shell = sh;
      p = (await sh.liveCards?.().catch(() => null)) ?? null;
    });
  });

  async function change(next: Partial<LiveCardsPrefs>) {
    if (!shell?.setLiveCards || !p) return;
    try {
      p = (await shell.setLiveCards({ ...p, ...next })) ?? p;
    } catch (e) {
      app.fail(e);
    }
  }
  function arrows(e: KeyboardEvent) {
    if (!p) return;
    const d = e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    const next = LOCKS[(LOCKS.indexOf(p.lock) + d + LOCKS.length) % LOCKS.length];
    void change({ lock: next });
    (e.currentTarget as HTMLElement).querySelector<HTMLElement>(`[data-v="${next}"]`)?.focus();
  }
</script>

{#if p}
  <h4 class="hd">{WLC.head}</h4>
  <div class="card pu lc">
    <button class="fl sw k" role="switch" aria-checked={p.on} data-live={p.on ? 'on' : 'off'} onclick={() => change({ on: !p?.on })}>
      <span class="bx" class:on={p.on}>{#if p.on}<Icon name="check" size={10} />{/if}</span>
      <span class="swt"><b>{WLC.switch}</b><span class="pust">{WLC.stateWord[p.on ? 'on' : 'off']}</span><span>{p.on ? WLC.on : WLC.off}</span></span>
    </button>
    {#if p.on}
      <div class="srow lcrow">
        <span class="sl" id="lc-lock">{WLC.lockHead}</span>
        <span class="seg3" role="radiogroup" aria-labelledby="lc-lock" aria-describedby="lc-lock-does" tabindex="-1" onkeydown={arrows}>
          {#each LOCKS as l (l)}
            <button class="k" role="radio" data-v={l} tabindex={p.lock === l ? 0 : -1} class:on={p.lock === l} aria-checked={p.lock === l} onclick={() => change({ lock: l })}>{WLC.lockNames[l]}</button>
          {/each}
        </span>
        <p class="lcdoes" id="lc-lock-does">{WLC.lockDoes[p.lock]}</p>
      </div>
    {/if}
  </div>
{/if}

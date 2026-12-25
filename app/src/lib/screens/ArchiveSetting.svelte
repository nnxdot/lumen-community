<script lang="ts">
  // Settings → General → Archiving (round 9, SHELL-01), as the current Lumen's: when finished threads archive
  // themselves, Never, When the agent is done, or After a few quiet days (1, 2, 3, 7, 14 or 30). It is the engine's
  // setting (`autoArchive`, PROTOCOL-2.md), shown where the engine has archive. A component of its own in General,
  // drawn with General's own rows (PickRow: a menu on a computer, a row that opens a sheet on a phone and the Fold),
  // its one line of help what the chosen rule does, as the access row's is.
  import { useApp } from '../state/context';
  import PickRow, { type Pick } from './settings/PickRow.svelte';
  import { setSettings } from '../state/settings';
  import type { AutoArchive } from '../protocol/types';
  import { WF } from '../words-filing';
  import { WSH } from './settings/words-r23s-shell';

  /** Round 23 (Threads): rows of "Around a thread"'s card, no heading or card of their own. */
  let { bare = false }: { bare?: boolean } = $props();

  const app = useApp();
  const auto = $derived(app.settings?.autoDone ?? { days: 0, merged: false });
  const save = (days: number, merged: boolean) => setSettings(app, { autoDone: { days, merged } });
  const DAYS = [1, 2, 3, 7, 14, 30];
  const rule = $derived<AutoArchive>(app.settings?.autoArchive ?? { when: 'off' });
  const word = $derived(rule.when === 'whenDone' ? WF.whenDone : rule.when === 'afterDays' ? WF.afterDays : WF.never);
  const days = $derived(rule.when === 'afterDays' ? rule.days : 7);
  const pick = (a: AutoArchive) => setSettings(app, { autoArchive: a });
  const choices: Pick[] = [
    { id: 'off', label: WF.never },
    { id: 'whenDone', label: WF.whenDone },
    { id: 'afterDays', label: WF.afterDays },
  ];
  const dayOpts: Pick[] = DAYS.map((d) => ({ id: String(d), label: WF.days(d) }));
  const help = $derived(rule.when === 'off' ? WF.ruleText.off : `${WF.ruleText[rule.when]} ${WF.archiveHelp}`);
</script>

{#snippet rows()}
    <PickRow label="Mark inactive threads done" help="Only finished replies. Pinned threads, active work and reviews stay open."
      value={auto.days ? WF.days(auto.days) : WF.never} options={[{ id: '0', label: WF.never }, ...dayOpts]}
      chosen={String(auto.days)} onPick={(n) => save(Number(n), auto.merged)} />
    {#if app.has('pull-requests')}
      <button class="fl sw k" role="switch" aria-checked={auto.merged} onclick={() => save(auto.days, !auto.merged)}>
        <span class="bx" class:on={auto.merged}></span>
        <span class="swt"><b>Mark done when a pull request merges</b><span>Applies when Lumen sees a linked pull request merge and the thread is idle.</span></span>
      </button>
    {/if}
    <PickRow label={bare ? WSH.archiveLabel : WF.archiveRule} {help} value={word} options={choices} chosen={rule.when} onPick={(w) => pick(w === 'afterDays' ? { when: 'afterDays', days } : ({ when: w } as AutoArchive))} />
    {#if rule.when === 'afterDays'}
      <PickRow label={WF.after} value={WF.days(days)} options={dayOpts} chosen={String(days)} onPick={(d) => pick({ when: 'afterDays', days: Number(d) })} />
    {/if}
{/snippet}

{#if app.settings && app.has('archive')}
  {#if bare}{@render rows()}{:else}
    <h4 class="hd">{WF.archiving}</h4>
    <div class="card">{@render rows()}</div>
  {/if}
{/if}

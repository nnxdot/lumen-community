<script lang="ts">
  // Requests to join (docs/JOIN.md) on a device already in her set: a computer's Account and Devices, a phone's
  // Account. A request says only that a phone signed in to her account asks; Approve… answers it, the phone then
  // shows six digits, and she types them here (there is no Approve key until six are typed). The approval is
  // signed by the device she is on: a phone's own key through its shell, a computer's own. Then four digits to type
  // on the new phone. Not mine ends it for everyone. Nothing here runs while nothing changes.
  import { accountOf } from './account.svelte';
  import { useApp } from '../state/context';
  import { knownShell } from '../shell/index';
  import Icon from '../ui/Icon.svelte';
  import type { AccountJoin } from '../protocol/types';
  import { WJ } from '../words-join';
  import './join.css';

  const app = useApp();
  const a = accountOf(app);
  const joins = $derived((a.s?.joins ?? []).filter((j) => j.expiresAt > app.now || j.state === 'ended' || j.state === 'confirm'));
  let typed = $state<Record<string, string>>({});
  let signFailed = $state<Record<string, boolean>>({});
  const signing = new Set<string>();
  const left = (j: AccountJoin) => Math.max(0, Math.floor((j.expiresAt - app.now) / 60_000));
  const digitsOf = (id: string) => (typed[id] ?? '').replace(/\D/g, '').slice(0, 6);

  // A member phone signs its own approval with its key (the shell's; the page never holds it).
  $effect(() => {
    for (const j of joins) {
      if (j.state !== 'signing' || !j.sign || signing.has(j.id)) continue;
      signing.add(j.id);
      const sign = knownShell?.signApproval;
      if (!sign) {
        signFailed = { ...signFailed, [j.id]: true };
        continue;
      }
      const signPq = knownShell?.signApprovalPq;
      // R20-PQ-IDS: with the phone's post-quantum signature too, when its shell has that key.
      void sign(j.sign)
        .then(async (sig) => {
          const pqsig = signPq ? await signPq(j.sign).catch(() => null) : null;
          return a.call('account.join.signed', pqsig ? { id: j.id, sig, pqsig } : { id: j.id, sig });
        })
        .catch(() => (signFailed = { ...signFailed, [j.id]: true }));
    }
  });

  function approve(e: SubmitEvent, id: string) {
    e.preventDefault();
    const d = digitsOf(id);
    if (d.length === 6) void a.call('account.join.approve', { id, digits: d });
  }
</script>

{#if joins.length}
  <h4 class="hd">{WJ.head}</h4>
  <div class="card jreq" data-join-requests>
    {#each joins as j (j.id)}
      <div class="jrow" data-join={j.id} data-state={j.state}>
        <span class="jic" aria-hidden="true"><Icon name="smartphone" size={16} /></span>
        <div class="jbody">
          {#if j.state === 'asks'}
            <b>{WJ.asks}</b>
            <small>{WJ.asksNote(left(j))}</small>
            <small data-own-devices>{WJ.ownDevices}</small>
            <div class="jkeys">
              <button class="btn out k" disabled={a.busy} onclick={() => a.call('account.join.refuse', { id: j.id })}>{WJ.notMine}</button>
              <button class="btn pri k" disabled={a.busy} onclick={() => a.call('account.join.start', { id: j.id })}><Icon name="shield-check" size={14} />{WJ.approve}</button>
            </div>
          {:else if j.state === 'elsewhere'}
            <b>{WJ.asks}</b>
            <small>{WJ.elsewhere}</small>
          {:else if j.state === 'waiting'}
            <b>{WJ.asks}</b>
            <small role="status"><span class="dot wait"></span>{WJ.waiting}</small>
            <div class="jkeys"><button class="btn out k" onclick={() => a.call('account.join.refuse', { id: j.id })}>{WJ.cancel}</button></div>
          {:else if j.state === 'typing'}
            <b class="bidi">{WJ.claims(j.name ?? '', j.os)}</b>
            <small>{WJ.claimsNote}</small>
            <small data-own-devices>{WJ.ownDevices}</small>
            <form class="jform" onsubmit={(e) => approve(e, j.id)}>
              <label class="jlab" for={`six-${j.id}`}>{WJ.typeSix}</label>
              <input
                id={`six-${j.id}`}
                class="field jdigits"
                inputmode="numeric"
                autocomplete="one-time-code"
                maxlength="7"
                aria-label={WJ.sixLabel}
                placeholder="000 000"
                value={typed[j.id] ?? ''}
                oninput={(e) => (typed = { ...typed, [j.id]: (e.currentTarget as HTMLInputElement).value })}
              />
              <small class="jtry">{WJ.oneTry}</small>
              <div class="jkeys">
                <button type="button" class="btn out k" onclick={() => a.call('account.join.refuse', { id: j.id })}>{WJ.notMine}</button>
                <button type="submit" class="btn pri k" disabled={a.busy || digitsOf(j.id).length !== 6}>{WJ.approveIt}</button>
              </div>
            </form>
          {:else if j.state === 'signing'}
            <b class="bidi">{WJ.claims(j.name ?? '', j.os)}</b>
            <small role="status">{signFailed[j.id] ? WJ.signFailed : WJ.signing}</small>
          {:else if j.state === 'confirm'}
            <b class="bidi">{WJ.confirmHead(j.name ?? '')}</b>
            <span class="jfour" data-confirm aria-live="polite">{j.confirm}</span>
            <small>{WJ.confirmNote}</small>
            <div class="jkeys"><button class="btn pri k" onclick={() => a.call('account.join.dismiss', { id: j.id })}>{WJ.done}</button></div>
          {:else}
            <b>{j.name ? WJ.claims(j.name, j.os) : WJ.asks}</b>
            <small role="status">{WJ.ended[j.why ?? 'ended']}</small>
            <div class="jkeys"><button class="btn out k" onclick={() => a.call('account.join.dismiss', { id: j.id })}>{WJ.dismiss}</button></div>
          {/if}
        </div>
      </div>
    {/each}
  </div>
{/if}

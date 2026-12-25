<script lang="ts">
  // One of a bot's channels (docs/CHANNELS.md): its row (the service, what it does now), and opened, its setting up:
  // the token (kept in the keystore, never shown again), the code to send there until she is bound, who it answers,
  // the level a job from there runs at, requests answered there, its name and face there, Remove.
  import type { Access, Bot, BotChannel, ChannelKind, ChannelPut } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import OfficialLumi from './OfficialLumi.svelte';
  import Icon from '../../ui/Icon.svelte';
  import { PLACE, PLACE_ICON, WCH } from './words-channels';
  import { WT } from '../../terms/words-terms';
  import '../../terms/terms.css';

  let { bot, kind, ch, keystore }: { bot: Bot; kind: ChannelKind; ch?: BotChannel; keystore: boolean } = $props();
  const app = useApp();
  let open = $state(false);
  let custom = $state<boolean>();
  const official = $derived(kind === 'discord' && app.has('official-lumi'));
  let linked = $state(false);
  $effect(() => {
    if (!official) return;
    let active = true;
    linked = false;
    void app.engine.call('channel.lumi',{op:'local',botId:bot.id})
      .then(info => { if (active) linked = !!info.linked; }).catch(() => {});
    return () => { active = false; };
  });
  const own = $derived(!official || (custom ?? (!!ch?.token && !linked)));
  let token = $state('');
  let appToken = $state('');
  let busy = $state(false);
  const place = $derived(PLACE[kind]);
  const now = $derived(ch?.state ?? 'off');
  const tone = $derived(now === 'ready' ? 'g' : now === 'failed' ? 'r' : now === 'binding' ? 'a' : 'm');
  const needsApp = $derived(kind === 'slack');
  const canSave = $derived(!busy && keystore && (!!token.trim() || (needsApp && !!appToken.trim())));
  // The code's minutes left, read when the card is drawn or changed: no timer runs for it.
  const left = $derived(ch?.codeUntil ? Math.max(0, Math.ceil((ch.codeUntil - app.now) / 60_000)) : 0);
  const LEVELS: Access[] = ['plan', 'acceptEdits', 'auto'];
  const rank = (a: Access) => LEVELS.indexOf(a === 'fullAccess' ? 'auto' : a);

  async function put(change: Omit<ChannelPut, 'botId' | 'kind'>) {
    busy = true;
    try {
      await app.engine.call('channel.put', { botId: bot.id, kind, ...change });
      return true;
    } catch (e) {
      app.warn(e instanceof Error ? e.message : String(e));
      return false;
    } finally {
      busy = false;
    }
  }
  async function saveTokens() {
    if (!canSave) return;
    const ok = await put({ ...(token.trim() ? { token: token.trim() } : {}), ...(appToken.trim() ? { appToken: appToken.trim() } : {}), on: true });
    if (ok) {
      token = '';
      appToken = '';
    }
  }
  async function remove() {
    busy = true;
    try {
      await app.engine.call('channel.remove', { botId: bot.id, kind });
      open = false;
    } catch (e) {
      app.warn(e instanceof Error ? e.message : String(e));
    } finally {
      busy = false;
    }
  }
</script>

<div class="chn-card" class:open data-channel={kind}>
  <button class="chn-row k" aria-expanded={open} onclick={() => (open = !open)}>
    <span class="chn-ic" aria-hidden="true"><Icon name={PLACE_ICON[kind]} size={16} /></span>
    <span class="chn-txt">
      <b>{place}</b>
      <span class="chn-st t-{linked ? 'g' : tone}">{#if linked}<i class="chn-dot" aria-hidden="true"></i><span class="ell">{now === 'ready' ? 'Lumi + own bot' : 'Official Lumi'}</span>{:else if ch}<i class="chn-dot" aria-hidden="true"></i><span class="ell bidi">{WCH.state(now, ch.owner?.name)}</span>{:else}{WCH.setUp}{/if}</span>
    </span>
    {#if ch?.handle}<span class="chn-handle ell">{ch.handle}</span>{/if}
    <Icon name={open ? 'chevron-up' : 'chevron-down'} size={15} />
  </button>
  {#if open}
    <div class="chn-body" class:discord-panel={official}>
      {#if official}
        <div class="seg3 discord-tabs" role="group" aria-label="Discord connection">
          <button class="k" class:on={!own} aria-pressed={!own} onclick={() => { custom = false; token = ''; }}>Official Lumi</button>
          <button class="k" class:on={own} aria-pressed={own} onclick={() => custom = true}>Your own bot</button>
        </div>
      {/if}
      {#if !own}
        {#key bot.id}<OfficialLumi {bot} onLink={(value) => linked = value} />{/key}
      {:else}
      {#if official}
        <div class="own-intro"><span><Icon name="message-square" size={20}/></span>
          <div><b>Your own Discord bot</b><p class="snote">Use {bot.name}’s own name and avatar. This computer connects directly to Discord.</p></div>
        </div>
      {/if}
      {#if ch?.problem}<p class="snote out bad chn-prob" role="status"><Icon name="circle-alert" size={14} />{ch.problem}</p>{/if}
      {#if !ch?.token}<p class="snote chn-how">{WCH.howTo[kind]}</p>{/if}
      {#if !keystore}
        <p class="snote out bad">{WCH.noKeystore}</p>
      {:else}
        <div class="srow chn-tok">
          <label class="sl" for="chn-{kind}-tok">{WCH.token}</label>
          <input id="chn-{kind}-tok" class="field" type="password" autocomplete="off" spellcheck="false" placeholder={ch?.token ? WCH.tokenKept : ''} bind:value={token} />
        </div>
        {#if needsApp}
          <div class="srow chn-tok">
            <label class="sl" for="chn-{kind}-app">{WCH.appToken}</label>
            <input id="chn-{kind}-app" class="field" type="password" autocomplete="off" spellcheck="false" placeholder={ch?.appToken ? WCH.tokenKept : 'xapp-…'} bind:value={appToken} />
          </div>
        {/if}
        <div class="chn-keys">
          <span class="snote chn-kept">{#if ch?.token}<Icon name="lock" size={13} />{WCH.tokenKeptNote}{/if}</span>
          <button class="btn pri sm k" aria-disabled={!canSave} onclick={saveTokens}>{WCH.save}</button>
        </div>
      {/if}

      {#if ch?.token}
        <button class="fl sw k" role="switch" aria-checked={ch.on} onclick={() => put({ on: !ch.on })}>
          <span class="bx" class:on={ch.on}>{#if ch.on}<Icon name="check" size={10} />{/if}</span>
          <span class="swt"><b>{WCH.on}</b><span>{WCH.onNote(place, ch.on)}</span></span>
        </button>
      {/if}

      {#if ch?.on && !ch.owner && ch.claim}
        <!-- r17-terms: the code makes a claim, which she confirms here on her own device before it can start a job. -->
        <div class="chn-code chn-claim" role="group" aria-label={WT.claimAsk(ch.claim.name, place, bot.name)} data-claim>
          <b class="chn-claimq bidi">{WT.claimAsk(ch.claim.name, place, bot.name)}</b>
          <span class="snote">{WT.claimLead}</span>
          <span class="chn-keys"><button class="btn pri sm k" onclick={() => put({ confirm: true })}>{WT.claimYes}</button><button class="btn out sm k" onclick={() => put({ confirm: false })}>{WT.claimNo}</button></span>
        </div>
      {:else if ch?.on && !ch.owner && ch.code && left > 0}
        <div class="chn-code" role="group" aria-label={WCH.codeHead}>
          <span class="chn-codehd">{WCH.codeHead}</span>
          <span class="chn-digits" aria-label={ch.code.split('').join(' ')}>{ch.code.slice(0, 3)}<i></i>{ch.code.slice(3)}</span>
          <span class="snote">{WCH.codeNote(place, ch.handle)}</span>
          <span class="snote out">{WCH.codeLeft(left)}</span>
          <span class="snote" data-bind-own>{WT.bindOwn}</span>
        </div>
      {:else if ch?.on && !ch.owner}
        <div class="chn-keys"><span class="snote out">{WCH.codeGone}</span><button class="btn out sm k" onclick={() => put({ bind: true })}>{WCH.newCode}</button></div>
      {/if}
      {#if ch?.owner}
        <div class="chn-keys">
          <span class="chn-owner"><Icon name="user" size={14} /><span class="bidi">{WCH.bound(ch.owner.name, place)}</span></span>
          <button class="lk k" onclick={() => put({ bind: true })}>{WCH.rebind}</button>
        </div>
      {/if}

      {#if ch}
        <h5 class="chn-sub">{WCH.level}</h5>
        <div class="seg3 chn-lv" role="radiogroup" aria-label={WCH.level}>
          {#each LEVELS as a (a)}
            <button class="k" class:on={ch.access === a} role="radio" aria-checked={ch.access === a} aria-disabled={rank(a) > rank(bot.access)} onclick={() => rank(a) <= rank(bot.access) && put({ access: a })}>{WCH.levels[a]}</button>
          {/each}
        </div>
        <p class="snote">{WCH.levelNote(bot.name, bot.access)}</p>
        {#if kind !== 'slack'}
          <button class="fl sw k" role="switch" aria-checked={!!ch.approvals} onclick={() => put({ approvals: !ch.approvals })}>
            <span class="bx" class:on={ch.approvals}>{#if ch.approvals}<Icon name="check" size={10} />{/if}</span>
            <span class="swt"><b>{WCH.approvals}</b><span>{ch.approvals ? WCH.approvalsNote : WCH.approvalsOff}</span></span>
          </button>
        {/if}
        <p class="snote chn-face"><Icon name="info" size={13} />{WCH.face[kind]}</p>
        {#if ch.profile}<p class="snote out bad">{WCH.profileFailed(ch.profile)}</p>{/if}
        <div class="chn-keys">
          <span class="snote">{WCH.removeNote(place)}</span>
          <button class="lk red k" aria-disabled={busy} onclick={remove}>{WCH.remove}</button>
        </div>
      {/if}
      {/if}
    </div>
  {/if}
</div>


<style>
  :global(.b24 .chn3) .discord-panel.chn-body {padding:14px;gap:12px;min-width:0}
  .discord-tabs{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));align-self:stretch}
  .discord-tabs button{text-align:center;font-weight:600;padding:0 3px;min-height:35px}
  .own-intro{display:flex;gap:10px;align-items:center;padding:12px;border-radius:var(--radius-12);background:color-mix(in srgb,var(--color-acc) 9%,transparent);font-size:var(--text-13)}
  .own-intro span{color:var(--color-acc-tx);flex:none}
  .own-intro div{min-width:0;overflow-wrap:anywhere}
</style>

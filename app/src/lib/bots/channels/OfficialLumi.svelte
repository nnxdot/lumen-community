<script lang="ts">
  import { onMount } from 'svelte';
  import type { Access, Bot, DiscordStyle, Params, Reply } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import Personality from './DiscordStyle.svelte';
  import ReportReview from './ReportReview.svelte';
  import { openBots } from '../open';
  import BotFace from '../BotFace.svelte';
  import { WCH } from './words-channels';

  let { bot, onLink }: { bot: Bot; onLink: (linked:boolean)=>void } = $props();
  const app = useApp();
  type Action = Params<'channel.lumi'>['op'];
  let info = $state<Reply<'channel.lumi'>>();
  let available = $state<Bot[]>([]);
  let busy = $state(false);
  let error = $state('');
  let disconnect = $state(false);
  let copied = $state(false);
  const levels: Access[] = ['plan', 'acceptEdits', 'auto'];
  const install = 'https://discord.com/oauth2/authorize?client_id=1564293252301987910&integration_type=1&scope=applications.commands';

  async function update(op: Action, botId = bot.id, access?: Access, autoReports?: boolean, style?: DiscordStyle) {
    if (busy) return false;
    busy = true;
    error = '';
    try {
      info = await app.engine.call('channel.lumi', {
        op, botId, ...(style?{style}:{}), ...(autoReports !== undefined ? {autoReports} : {}), ...(access ? {access} : {}),
        ...(op === 'confirm' ? { id: info?.id, nonce: info?.nonce } : {})
      });
      onLink(info.bots.some(b => b.id === bot.id));
      if (op !== 'get') copied = false;
      disconnect = false;
      return true;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
      return false;
    } finally {
      busy = false;
    }
  }
  onMount(() => {
    void app.engine.call('bots.get', {peek:true}).then(r => available = r.bots).catch(() => available = [bot]);
    void update('get');
  });
  $effect(() => {
    if (!info?.code || error) return;
    const timer = setInterval(() => void update('get'), 3500);
    return () => clearInterval(timer);
  });
</script>

<div class="official" aria-label="Official Lumi" role="group">
  <img src="/lumi-discord.webp" alt="" width="920" height="368" />
  <div class="heading"><b>Official Lumi</b><small>Lumen Pro</small></div>
  {#if error}
    <p class="snote bad" role="alert">{error}</p>
    <div class="line">
      {#if /sign in/i.test(error)}<button class="btn pri sm k" onclick={() => app.openSettings('account')}>Open Account</button>{/if}
      <button class="lk k" disabled={busy} onclick={() => update('get')}>Try again</button>
    </div>
  {:else if !info}
    <p class="snote">Checking your connection…</p>
  {:else if info.owner}
    <div class="owner line"><Icon name="check" size={16}/><b>@{info.owner}</b><span>Linked · This computer</span>
      <button class="ib k" aria-label="Refresh Discord reports" data-tip="Refresh Discord reports" disabled={busy} onclick={() => update('get')}><Icon name="refresh-cw" size={15}/></button>
    </div>
    {#if info.autoReports}
      {#each [...new Set(info.reports?.map(r => r.botId))] as id}
        <button class="lk k" onclick={() => openBots(app, id, 'chat')}>Review in {available.find(b => b.id === id)?.name ?? 'bot'} chat →</button>
      {/each}
    {:else}
      <!-- A Build 45 engine only exposes pending reports through Settings. -->
      {#each info.reports ?? [] as legacy (legacy.nonce)}
        {@const source = available.find(b => b.id === legacy.botId)}
        {#if source}
          <ReportReview {legacy} bot={source} note={{botId:source.id,kind:'channel',entryId:legacy.nonce}}/>
        {/if}
      {/each}
    {/if}
    {#each info.bots as b, i (b.id)}
      {@const saved = info.styles?.find(v=>v.id===b.id)?.style}
      {@const local = available.find(x => x.id === b.id)}
      <div class="linked" data-default={i===0}>
        <div class="line">
          {#if local}<BotFace bot={local} px={23} />{/if}
          <b class="ell">{b.name}</b>
          {#if i === 0}<small>Default</small>
          {:else}<button class="lk k" disabled={busy} onclick={() => update('default', b.id)}>Make default</button>{/if}
        </div>
        <div class="actions">
        {#if local && !local.on}<span class="off">Bot is off</span>{/if}
        <div class="seg3 chn-lv" role="group" aria-label={b.name + ' access'}>
          {#each levels as level}
            <button class="k" class:on={level === b.access} aria-pressed={level === b.access} disabled={busy} onclick={() => update('access', b.id, level)}>{WCH.levels[level]}</button>
          {/each}
        </div>
        <button class="lk k" disabled={busy} aria-label={'Disconnect '+b.name} onclick={() => update('remove', b.id)}>Disconnect</button>
        </div>
        {#if saved}
          <Personality {saved} {busy} save={style=>update('style',b.id,undefined,undefined,style)}/>
        {/if}
        {#if info.autoReports}
          {@const enabled = info.autoReports.includes(b.id)}
          <div class="automatic">
            <span><strong>Auto-send reports</strong>
              <span class="hint">{local?.lumi ? 'Lumi already sends named requests within its Discord access and returns replies privately. Turn this on to also forward reports to higher-access threads.' : 'Forward reports to a single unfinished thread you name on this computer.'} Full access threads can run commands without asking.</span>
            </span>
            <button class="chn-sw k" role="switch" aria-label={'Auto-send reports for ' + b.name}
              aria-checked={enabled} disabled={busy} onclick={() => update('autoReports', b.id, undefined, !enabled)}>
              <span class="bx"></span>
            </button>
          </div>
        {/if}
      </div>
    {/each}
    {#each available.filter(b => !info?.bots.some(x => x.id === b.id)) as other (other.id)}
      <button class="line add k" disabled={busy} onclick={() => update('add', other.id)}>
        <BotFace bot={other} px={23} /><span class="ell">Connect {other.name}</span>
      </button>
    {/each}
    <p class="snote">Each bot starts at Plan and can never exceed its own permissions. Auto can run commands without asking. Other approvals stay in Lumen.</p>
    {#if info.bots.length}
      <p class="snote">Use <b>/bots</b> to see your list or <b>/ask</b> to pick one privately.</p>
      <div class="example"><b>@Lumi ask {info.bots.find(b => b.name.toLowerCase() !== 'lumi')?.name ?? info.bots[0].name}: What changed?</b>
        <p class="snote">Named bot requests and project work get private replies. For general chat, mention Lumi or reply to a channel answer. Your default bot’s agent answers publicly using recent public replies in that channel. Say “forget this conversation” to clear that context.</p>
      </div>
    {/if}
    {#if disconnect}
      <p class="snote">Disconnect every bot from @{info.owner}?</p>
      <div class="line"><button class="btn out sm k" disabled={busy} onclick={() => update('unlink')}>Disconnect all</button><button class="lk k" onclick={() => disconnect = false}>Cancel</button></div>
    {:else}
      <button class="lk red k" onclick={() => disconnect = true}>Unlink Discord account</button>
    {/if}
  {:else}
    <p class="snote">Talk to {bot.name} and your other bots through one Discord app. Your computer runs the agents. Discord and Lumen’s relay process the messages and replies.</p>
    <div class="line">
      <a class="btn out sm k" href={install} target="_blank" rel="noreferrer">Add to my Discord ↗</a>
      <a class="lk k" href="https://discord.com/oauth2/authorize?client_id=1564293252301987910&integration_type=0&scope=bot%20applications.commands&permissions=1024" target="_blank" rel="noreferrer">Add to a server ↗</a>
    </div>
    {#if info.nonce}
      <p class="snote">Is <b>@{info.name}</b> ({info.id}) your Discord account? Confirming lets it use {bot.name} on your subscription. Only approve your own account.</p>
      <div class="line">
        <button class="btn pri sm k" disabled={busy} onclick={() => update('confirm')}>Yes, connect</button>
        <button class="lk k" disabled={busy} onclick={() => update('start')}>Reject</button>
      </div>
    {:else if info.code}
      <p class="snote">Run <b>/lumi-link</b> in Discord. Use this private code within 10 minutes. Never post it as a message.</p>
      <div class="line linkcode">
        <code>{info.code}</code>
        <button class="lk k" onclick={() => navigator.clipboard.writeText(info?.code ?? '').then(() => copied=true).catch(() => app.warn('Select and copy the code.'))}>{copied ? 'Copied' : 'Copy'}</button>
      </div>
      <button class="lk k" disabled={busy} onclick={() => update('start')}>New code</button>
    {:else}
      <button class="btn pri sm k" disabled={busy} onclick={() => update('start')}>Get a linking code</button>
    {/if}
  {/if}
</div>
<style>
  .automatic{display:flex;align-items:center;gap:9px;font-size:13px;padding:9px 0 3px;border-top:1px solid var(--rule);margin-top:6px}
  .automatic .hint{display:block;line-height:1.45;margin-top:3px;color:var(--color-m1);font-size:12px}
  .official,.linked{display:grid;grid-template-columns:minmax(0,1fr);gap:9px;overflow-wrap:anywhere}
  .official img{width:100%;height:auto;max-height:182px;object-fit:cover;border-radius:var(--radius-12)}
  .heading,.line{display:flex;align-items:center;gap:8px;flex-wrap:wrap;font-size:13px}
  small{color:var(--m1);font-size:12px}
  .linked,.add{background:color-mix(in srgb,var(--color-acc) 4%,transparent);border:1px solid var(--rule);padding:10px;border-radius:var(--radius-12)}
  .linked .seg3{display:grid;grid-template-columns:repeat(3,minmax(0,1fr))}
  .linked .seg3 button{padding:0 2px;min-height:32px}
  .heading b{font-size:16px}
  .heading small,.linked small{color:var(--color-acc-tx);padding:3px 7px;background:color-mix(in srgb,var(--color-acc) 10%,transparent);border-radius:var(--radius-8);font-weight:600}
  .linked .line b{flex:1;min-width:64px}
  .line.add{flex-wrap:nowrap;color:var(--tx);font-weight:600}
  .official .snote{line-height:1.5;font-size:13px}
  .official button,.official a{min-height:30px}
  .official a{display:flex;align-items:center}
  .example{border-inline-start:2px solid var(--color-acc);padding:2px 10px;font-size:13px}
  .example b{color:var(--color-acc-tx)}
  .actions{display:flex;align-items:center;gap:8px;flex-wrap:wrap}
  .actions .lk{color:var(--m1);margin-inline-start:auto;font-size:12px}
  .owner{color:var(--color-acc-tx);gap:6px}
  .owner span,.off{color:var(--m1);font-size:12px}
  .linked .actions .seg3{margin:0;min-width:0;width:min(214px,100%)}
  .linked .seg3 button{text-align:center}
  .official .lk{color:var(--color-acc-tx)}
  .official .lk.red{color:var(--color-bad,var(--tx))}
  .linkcode{padding:8px 12px;border:1px solid var(--rule);border-radius:var(--radius-10);background:var(--s1);justify-content:space-between}
  .linkcode code{font-size:15px}
  .official small{font-size:11px}
  .linked .line b{font-size:14px}
  .official .btn{padding-inline:14px}
  .official .heading {margin-top:4px}
  .official .linked{gap:5px;padding:12px}
  @media (pointer:coarse){.official button,.official a,.linked .seg3 button{min-height:42px}}
  .add:hover{background:var(--hov)}
  .official .lk,.official .btn{justify-self:start;white-space:normal;text-align:left;max-width:100%}
  .line .ell{min-width:0;max-width:100%}
  code{user-select:text;letter-spacing:.09em}
</style>

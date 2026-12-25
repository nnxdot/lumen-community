<script lang="ts">
  // A bot's webhooks (BOTS-11, docs/CHANNELS.md): each with how often it was called, its switch and a new address;
  // a new one with its name, what to do, its level and its calls an hour. Its address is shown once, with a way to
  // try it. Only this computer reaches it; a public address comes with Lumen's relay (Lumen Pro), said in one line.
  import type { Access, Bot } from '../../protocol/types';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { dayTime } from '../../words-schedules';
  import { chans, copy } from './channels.svelte';
  import { WCH } from './words-channels';
  import { WB24 } from '../words-r24-botset';

  let { bot }: { bot: Bot } = $props();
  const app = useApp();
  const mine = $derived(chans.hooks.filter((h) => h.botId === bot.id));
  let making = $state(false);
  let name = $state('');
  let text = $state('');
  let access = $state<Access>('plan');
  let perHour = $state(20);
  let shown = $state<{ id: string; url: string } | null>(null);
  const LEVELS: Access[] = ['plan', 'acceptEdits', 'auto'];
  const rank = (a: Access) => LEVELS.indexOf(a === 'fullAccess' ? 'auto' : a);
  const can = $derived(!!name.trim() && !!text.trim() && perHour >= 1 && perHour <= 120);

  async function make() {
    if (!can) return;
    try {
      const r = await app.engine.call('hook.create', { name: name.trim(), botId: bot.id, text: text.trim(), access, perHour: Math.round(perHour) });
      if (r.url) shown = { id: r.hook.id, url: r.url };
      making = false;
      name = '';
      text = '';
    } catch (e) {
      app.warn(e instanceof Error ? e.message : String(e));
    }
  }
  async function newAddress(id: string) {
    try {
      const r = await app.engine.call('hook.update', { id, newAddress: true });
      if (r.url) shown = { id, url: r.url };
    } catch (e) {
      app.warn(e instanceof Error ? e.message : String(e));
    }
  }
  const call = (id: string, p: { on?: boolean }) => app.engine.call('hook.update', { id, ...p }).catch((e) => app.warn(String(e)));
  const remove = (id: string) => app.engine.call('hook.remove', { id }).catch((e) => app.warn(String(e)));
  const example = (url: string) => `curl -X POST ${url} -d '{"status":"failed"}'`;
</script>

<!-- Round 24 (lane botset): one row in the bot's "Outside Lumen" box, its webhooks under it. -->
<div class="chn-hooks bsubg">
  <div class="b24row chn-head">
    <span class="b24l2"><b>{WB24.webhooks}</b><span>{mine.length ? WB24.nHooks(mine.length) : WB24.none} · {WB24.hooksWhere}</span></span>
    {#if !making}<button class="btn out sm k chn-add" onclick={() => (making = true)}><Icon name="plus" size={14} />{WB24.newKey}</button>{/if}
  </div>
  {#each mine as h (h.id)}
    <div class="chn-hook">
      <div class="chn-hookrow">
        <span class="chn-ic" aria-hidden="true"><Icon name="link" size={15} /></span>
        <span class="chn-txt">
          <b class="ell bidi">{h.name}</b>
          <span class="chn-st t-m"><span class="ell">{WCH.hookCount(h.count, h.lastAt ? dayTime(h.lastAt, app.minute) : undefined)}</span></span>
          {#if h.refused}<span class="chn-st t-a"><span class="ell">{WCH.hookRefused(h.refused)}</span></span>{/if}
        </span>
        <button class="chn-sw k" role="switch" aria-checked={h.on} aria-label={h.name} onclick={() => call(h.id, { on: !h.on })}><span class="bx"></span></button>
      </div>
      {#if shown?.id === h.id}
        <div class="chn-addr" role="group" aria-label={WCH.hookAddress}>
          <span class="chn-codehd">{WCH.hookAddress}</span>
          <code class="chn-url">{shown.url}</code>
          <span class="snote out">{WCH.hookAddressNote}</span>
          <span class="chn-codehd">{WCH.hookExample}</span>
          <code class="chn-url">{example(shown.url)}</code>
          <div class="chn-keys">
            <button class="btn out sm k" onclick={async () => (await copy(shown!.url)) ? app.say(WCH.hookCopied) : app.warn('Copy did not work here')}><Icon name="copy" size={14} />{WCH.hookCopy}</button>
            <button class="btn pri sm k" onclick={() => (shown = null)}>{WCH.hookDone}</button>
          </div>
        </div>
      {:else}
        <div class="chn-keys chn-hookkeys">
          <span class="snote chn-what">{h.text}</span>
          <span class="chn-acts"><button class="lk k" onclick={() => newAddress(h.id)}>{WCH.hookNewAddress}</button><button class="lk red k" onclick={() => remove(h.id)}>{WCH.remove}</button></span>
        </div>
      {/if}
    </div>
  {/each}
  {#if making}
    <div class="chn-form">
      <div class="chn-field"><label class="sl" for="hk-name">{WCH.hookName}</label><input id="hk-name" class="field" maxlength="80" bind:value={name} placeholder={WCH.hookNamePh} /></div>
      <div class="chn-field"><label class="sl" for="hk-text">{WCH.hookText}</label>
      <textarea id="hk-text" class="field area" rows="3" maxlength="8000" bind:value={text} placeholder={WCH.hookTextPh}></textarea></div>
      <div class="seg3 chn-lv" role="radiogroup" aria-label={WCH.level}>
        {#each LEVELS as a (a)}
          <button class="k" role="radio" aria-checked={access === a} aria-disabled={rank(a) > rank(bot.access)} onclick={() => rank(a) <= rank(bot.access) && (access = a)}>{WCH.levels[a]}</button>
        {/each}
      </div>
      <div class="srow"><label class="sl" for="hk-hour">{WCH.hookPerHour}</label><input id="hk-hour" class="field bsnum" type="number" min="1" max="120" bind:value={perHour} /></div>
      <p class="snote">{WCH.hooksNote}</p>
      <p class="snote">{WCH.hooksLocal}</p>
      <div class="chn-keys"><span class="sp"></span><button class="btn out sm k" onclick={() => (making = false)}>{WCH.hookCancel}</button><button class="btn pri sm k" aria-disabled={!can} onclick={make}>{WCH.hookMake}</button></div>
    </div>
  {/if}
</div>

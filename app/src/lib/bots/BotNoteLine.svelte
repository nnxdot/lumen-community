<script lang="ts">
  // A bot's notice: in a thread, its answer to a mention (its face, name and the answer, with a key to its chat). In
  // its own chat (round 9): a watched thread as a card (needs you, failed, finished), another bot asking, and the
  // small centred lines: a limit, "Working on it", stuck, stopped, a secret given or not, pictures not sent.
  import { tick } from 'svelte';
  import type { NoticeEntry } from '../protocol/types';
  import { useApp } from '../state/context';
  import Markdown from '../markdown/Markdown.svelte';
  import BotLabel from '../ui/BotLabel.svelte';
  import Icon from '../ui/Icon.svelte';
  import BotFace from './BotFace.svelte';
  import ThreadCard from './ThreadCard.svelte';
  import { bots } from './bots.svelte';
  import { openBots } from './open';
  import { WBT } from './words-bots';
  import { WBU } from './words-botsui';

  let { e, owner, replies = [] }: { e: NoticeEntry; owner?: string; replies?: NoticeEntry[] } = $props();
  const app = useApp();
  const b = bots(app);
  $effect(() => { if (!app.guest) void b.load(true); });
  let open = $state<boolean>();
  let draft = $state('');
  let sending = $state(false);
  let sent = $state<{text:string; before:number}>();
  let aside = $state<HTMLDivElement>();
  async function toggle() {
    open = !expanded;
    if (!open) return;
    await tick();
    const panel = aside;
    if (!panel) return;
    const field = panel.querySelector('textarea');
    field?.focus({ preventScroll:true });
    // Let the virtual list commit its new row heights before revealing the editor.
    requestAnimationFrame(() => requestAnimationFrame(() => {
      if (panel.isConnected && (!field || field === document.activeElement))
        (field?.form ?? panel).scrollIntoView({block:'nearest', behavior:'instant'});
    }));
  }
  const expanded = $derived(open ?? replies.length > 0);
  const stamp = (at:number) => new Date(at).toLocaleTimeString(undefined,{hour:'numeric',minute:'2-digit'});
  function asideKey(event: KeyboardEvent) {
    if (event.key !== 'Enter' || event.isComposing || event.shiftKey || event.altKey || event.ctrlKey || event.metaKey || app.layout !== 'computer') return;
    event.preventDefault();
    event.stopPropagation();
    (event.currentTarget as HTMLTextAreaElement).form?.requestSubmit();
  }
  async function send(event:SubmitEvent) {
    event.preventDefault();
    if (!owner || !bot || app.guest || sending || !draft.trim()) return;
    sending = true;
    try {
      const text = draft.trim();
      const before = replies.length;
      if (await b.mention(bot.id, owner, text, e.id)) {
        sent = { text, before };
        draft = '';
      }
    } finally { sending=false; }
  }
  const n = $derived(e.bot!);
  const bot = $derived(b.find(n.botId));
  const name = $derived(bot?.name ?? WBT.bot);
  const from = $derived(n.fromBot ? b.find(n.fromBot)?.name : undefined);
  const LINE: Record<string, [string, string]> = { limit: ['clock', ''], working: ['loader-circle', ''], stuck: ['clock', 'amber'], stopped: ['circle-pause', 'amber'], secret: ['shield', ''], parts: ['circle-alert', 'amber'] };
  const said = $derived(n.kind === 'parts' ? (n.text ?? '') : WBU.line(n, n.agentId ? app.agentName(n.agentId) : undefined));
</script>

{#if n.kind === 'answer'}
  {@const canReply = !!owner && !!bot && !e.relatedEntry && !app.guest && app.has('bot-asides')}
  <div class="msg ag botnote">
    {#if e.detail}<p class="question"><b>You · @{name}</b> {e.detail}</p>{/if}
    <div class="who">{#if bot}<BotFace {bot} size="conv" />{/if}{name}<BotLabel /><time>{stamp(e.at)}</time></div>
    {#if n.text}<Markdown text={n.text} streaming={false} />{/if}
    <div class="bot-actions">
      {#if canReply || replies.length}
        <button class="lk k" aria-expanded={expanded} data-reveal-editor={canReply ? true : undefined} onclick={toggle}>
          <Icon name="messages-square" size={14} />{expanded ? 'Hide aside' : 'Aside with ' + name}{replies.length ? ' · ' + replies.length : ''}
        </button>
      {/if}
      {#if bot && !app.guest}<button class="lk k open-bot" aria-label={WBT.openChat(name)} onclick={() => openBots(app, bot.id)}>Open chat <Icon name="arrow-up-right" size={13}/></button>{/if}
    </div>
    {#if expanded}
      <div class="bot-aside" bind:this={aside}>
        {#each replies as reply (reply.id)}
          <p class="question"><b>You</b> {reply.detail ?? ''}</p>
          <div class="who">{#if bot}<BotFace {bot} size="conv" />{/if}{name}<BotLabel /><time>{stamp(reply.at)}</time></div>
          <Markdown text={reply.bot?.text ?? ''} streaming={false}/>
        {/each}
        {#if sent && sent.before === replies.length}
          <p class="question" role="status"><b>Sent to {name}</b> {sent.text}</p>
        {/if}
        {#if canReply}
          <form onsubmit={send}>
            <div class="aside-entry">
              {#if bot}<BotFace {bot} size="conv" />{/if}
              <textarea rows="1" aria-label={'Aside with ' + name} placeholder={'Ask ' + name + '…'} bind:value={draft} disabled={sending} onkeydown={asideKey}></textarea>
              <button type="submit" class="k aside-send" aria-label={'Send to ' + name} data-tip={'Send to ' + name} disabled={sending || !draft.trim()}>
                <Icon name={sending ? 'loader-circle' : 'arrow-up'} size={17}/>
              </button>
            </div>
            <small>Also saved in {name}’s chat. Only {name} replies.</small>
          </form>
        {/if}
      </div>
    {/if}
  </div>
{:else if n.kind === 'needs' || n.kind === 'failed' || n.kind === 'finished'}
  <div class="bwatch">
    <p class="bwl">{WBT.note(n.kind, { title: n.title })}</p>
    {#if n.threadId}<div class="tcards"><ThreadCard id={n.threadId} /></div>{/if}
    {#if n.kind === 'failed' && n.text}<p class="bwd mono">{n.text}</p>{/if}
  </div>
{:else if n.kind === 'asked'}
  <div class="bwatch"><p class="bwl">{WBT.note('asked', { from })}{#if n.text}{' '}<span class="bld">{n.text}</span>{/if}</p></div>
{:else if LINE[n.kind] && said}
  <div class="bline" class:t-amber={LINE[n.kind][1] === 'amber'}>
    <span class="blp"><Icon name={LINE[n.kind][0]} size={14} /><span class="bidi">{said}</span></span>
  </div>
{/if}

<style>
  .botnote { min-width:0; overflow-wrap:anywhere; }
  .who time, small { font-size:12px; color:var(--color-m2); font-weight:400; }
  .who time { margin-left:auto; white-space:nowrap; }
  .question { margin:8px 0; white-space:pre-wrap; color:var(--color-m1); font-size:13px; }
  .bot-actions { display:flex; flex-wrap:wrap; gap:4px 14px; margin-top:6px; }
  .bot-actions button { min-height:32px; display:inline-flex; gap:5px; align-items:center; }
  .bot-aside { scroll-margin-bottom:48px; margin:6px 0 8px 10px; border-left:2px solid var(--color-bot); padding:2px 0 2px 14px; }
  .bot-actions .open-bot { color:var(--color-m1); }
  form { scroll-margin-block:46px; display:grid; grid-template-columns:minmax(0,1fr); gap:5px; margin-top:8px; }
  .aside-entry {
    display:flex; align-items:center; gap:9px; padding:5px 5px 5px 12px;
    border:1px solid var(--color-line); border-radius:var(--radius-14);
    background:var(--color-raise); box-shadow:var(--shadow-row);
  }
  .aside-entry:focus-within { border-color:var(--color-bot); }
  .aside-entry textarea {
    field-sizing:content; min-width:0; flex:1; min-height:22px; max-height:8lh; line-height:22px;
    color:var(--color-tx); font-size:14px; background:transparent; border:none;
    outline:none; padding:0; resize:none; overflow-y:auto;
  }
  .aside-entry textarea::placeholder { color:var(--color-m2); text-overflow:ellipsis; }
  .aside-send {
    display:grid; place-items:center; flex:none; width:30px; height:30px; border-radius:50%;
    color:var(--color-acc-on); background:var(--color-acc); align-self:end;
  }
  .aside-send:disabled { color:var(--color-m2); background:var(--color-s1); }
  @media(pointer:coarse){
    .bot-actions button{min-height:44px}
    .aside-entry textarea { font-size:16px; }
    .aside-send { width:44px; height:44px; }
  }
</style>

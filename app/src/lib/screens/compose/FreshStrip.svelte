<script lang="ts">
  // THREAD-44: above a long thread's box (60 messages, or its context past 60% where the engine says), a strip offers
  // a fresh thread: with a recap of this one in New thread's box, or plain. The project's choice keeps Ask each time,
  // Always recap or Don't suggest, on this device; the X puts it away for this thread. Not while the agent works, and
  // not for a bot's thread. As Lumen's FreshThreadNotice (ui/thread/FreshThread.kt).
  import './fresh-r27.css';
  import { float, join, leaving } from '../endcard/motion';
  import { DropdownMenu } from 'bits-ui';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import Menu from '../../ui/Menu.svelte';
  import PSheet from './PSheet.svelte';
  import { contextAgent, idleChoice } from './context-controls';
  import { WT9 } from './words-turn';
  import { dismissFresh, freshChoice, freshDismissed, isLong, setFreshChoice, startFresh, type FreshChoice } from './turn';

  let { id }: { id: string } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const v = $derived(app.detail?.id === id && app.detail.loaded ? app.detail : null);
  // svelte-ignore state_referenced_locally
  let hidden = $state(freshDismissed(id));
  // svelte-ignore state_referenced_locally
  let choice = $state<FreshChoice>(freshChoice(app.shells.get(id)?.projectId));
  const busy = $derived(s?.run === 'working' || s?.run === 'waiting');
  let now = $state(Date.now());
  const supported = $derived(contextAgent(s, app.info?.machineId, app.has('thread-context') && !app.guest));
  const idle = $derived(!!supported && !!s && !!v && idleChoice(s, now));
  $effect(() => {
    if (!supported || busy) return;
    const check = () => { now = Date.now(); };
    check();
    window.addEventListener('focus', check);
    const timer = setInterval(check, 60_000);
    return () => { clearInterval(timer); window.removeEventListener('focus', check); };
  });
  const shown = $derived(!idle && !!v && !!s && !hidden && choice !== 'off' && !busy && !app.isBot(s.agentId) && isLong(s, v.entries));
  const projectName = $derived(app.project(s?.projectId)?.name);
  const inWhere = $derived(projectName ? WT9.inProject(projectName) : WT9.noProject);
  function start(recap: boolean) {
    sheet = false;
    startFresh(app, id, recap);
    dismissFresh(id);
    hidden = true;
  }
  function pick(c: FreshChoice) {
    choice = c;
    sheet = false;
    setFreshChoice(s?.projectId, c);
  }
  const touch = $derived(app.layout !== 'computer');
  let sheet = $state(false);
  let box: HTMLElement | undefined = $state();
</script>

{#if shown}
  <div class="endr frow" role="region" aria-label={WT9.longThread} bind:this={box} in:join out:float onoutrostart={leaving}>
    <div class="eri">
      <span class="emk acc" aria-hidden="true">
        <svg viewBox="0 0 44 40" fill="none" stroke-linecap="round" stroke-linejoin="round">
          <rect x="6" y="7" width="22" height="27" rx="4" transform="rotate(-13 17 20)" fill="currentColor" opacity=".24" />
          <g transform="rotate(8 23 21)">
            <rect x="12" y="7" width="22" height="28" rx="4" fill="var(--color-acc)" />
            <path d="M18 15h7m-7 5h10m-10 5h6" stroke="var(--color-acc-on)" stroke-width="2" />
          </g>
          <path d="M34 1Q35 8 42 9Q35 10 34 17Q33 10 26 9Q33 8 34 1Z" fill="var(--color-amber)" stroke="var(--color-raise)" stroke-width="1.5" />
          <path d="M6 27q.5 4 5 5-4.5.5-5 5-.5-4.5-5-5 4.5-1 5-5Z" fill="currentColor" />
        </svg>
      </span>
      <span class="etx">
        <b class="etl"><span>{WT9.longLine}</span><span>{WT9.freshQuestion}</span></b>
        <span class="ew"><span>{WT9.freshLine}</span><span>{WT9.withRecapShort}</span></span>
      </span>
      <span class="ekey">
        <span class="esplit">
          <button class="ekb k fr27go" aria-label={WT9.withRecap} data-tip={WT9.startFreshTip} onclick={() => start(true)}>{WT9.startFresh}</button>
          {#if touch}
            <button class="ekb k fr27ar" aria-label={WT9.freshMore} aria-haspopup="dialog" aria-expanded={sheet} onclick={() => (sheet = true)}><Icon name="chevron-down" size={13} /></button>
          {:else}
            <Menu label={WT9.freshMore} tip={WT9.freshMore} cls="ekb k fr27ar" popCls="fr27pop" align="end">
              {#snippet button()}<Icon name="chevron-down" size={13} />{/snippet}
              <DropdownMenu.Item class="pi fr27two" onSelect={() => start(true)}><span class="fr27w"><b>{WT9.withRecapShort}</b><small>{WT9.withRecapLine}</small></span></DropdownMenu.Item>
              {#if choice !== 'recap'}<DropdownMenu.Item class="pi" onSelect={() => start(false)}><span class="ell">{WT9.withoutRecap}</span></DropdownMenu.Item>{/if}
              <DropdownMenu.Separator class="sepr" />
              <DropdownMenu.Group>
                <DropdownMenu.GroupHeading class="pgh"><span class="ell bidi">{inWhere}</span></DropdownMenu.GroupHeading>
                <DropdownMenu.Item class="pi" onSelect={() => pick('ask')}><span class="ell">{WT9.askEach}</span><span class="sp"></span>{#if choice === 'ask'}<Icon name="check" size={14} class="tick" />{/if}</DropdownMenu.Item>
                <DropdownMenu.Item class="pi" onSelect={() => pick('recap')}><span class="ell">{WT9.alwaysRecapShort}</span><span class="sp"></span>{#if choice === 'recap'}<Icon name="check" size={14} class="tick" />{/if}</DropdownMenu.Item>
                <DropdownMenu.Item class="pi" onSelect={() => pick('off')}><span class="ell">{WT9.neverAskShort}</span></DropdownMenu.Item>
              </DropdownMenu.Group>
            </Menu>
          {/if}
        </span>
      </span>
      <span class="eend"><button class="ib k frc" aria-label={WT9.dismiss} data-tip={WT9.dismiss} onclick={() => { dismissFresh(id); hidden = true; }}><Icon name="x" size={17} /></button></span>
    </div>
  </div>
  {#if sheet}
    <PSheet title={WT9.startFresh} from={box} onClose={() => (sheet = false)}>
      <button class="mrow k fr27two" onclick={() => start(true)}><span class="fr27w"><b>{WT9.withRecapShort}</b><small>{WT9.withRecapLine}</small></span></button>
      {#if choice !== 'recap'}<button class="mrow k" onclick={() => start(false)}><span class="ell">{WT9.withoutRecap}</span></button>{/if}
      <p class="sgh ell bidi">{inWhere}</p>
      <button class="mrow k" onclick={() => pick('ask')}><span class="ell">{WT9.askEach}</span><span class="sp"></span>{#if choice === 'ask'}<Icon name="check" size={16} />{/if}</button>
      <button class="mrow k" onclick={() => pick('recap')}><span class="ell">{WT9.alwaysRecapShort}</span><span class="sp"></span>{#if choice === 'recap'}<Icon name="check" size={16} />{/if}</button>
      <button class="mrow k" onclick={() => pick('off')}><span class="ell">{WT9.neverAskShort}</span></button>
    </PSheet>
  {/if}
{/if}

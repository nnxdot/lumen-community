<script lang="ts">
  // Settings → Account (docs/ACCOUNT.md): signed out by default, with what the account does and does not do; Sign in
  // with GitHub, where the code is typed at GitHub's page; then this computer in the list (switched at the computer),
  // Your computers as the account finds them, requests for a code, and signing out. The same part on a computer and on
  // a phone, where it shows the computer's account (the phone's one door) and leaves the computer's switches to it.
  // r12-settings ("this screen sucks, could be nicer"): one short line of what signing in gives, the sign-in key as the
  // screen's one clear action, the service address under Advanced (it is for people running their own relay); the
  // signed-in state as her GitHub name and face, her computers with the list switch at their head, and the sign-out
  // keys quiet at the foot; the code step as the code, Copy code and Open GitHub, and the wait in one line. A problem
  // with Lumen's own service is the service's, never her address's (`builtIn`).
  import './icons-r5';
  import { useApp } from '../../state/context';
  import { accountOf } from '../../account/account.svelte';
  import { openLink } from '../../state/link';
  import Icon from '../../ui/Icon.svelte';
  import { teamViews } from '../../teams/enabled';
  import Plans from '../../account/Plans.svelte';
  import AccountLoading from '../../account/AccountLoading.svelte';
  import { WA } from '../../words-account';
  import SetAsk from './SetAsk.svelte';
  import './account.css';
  import './account-r12.css';
  import './account-r23s.css';
  import { WD23 } from '../../devices/words-r23s-devices';
  // Round 23 settings (lane devices): GitHub for agents moved here from Devices (loaded with its own styles when the
  // engine has it).
  import { GitHubRow } from '../../state/lazy.svelte';

  const app = useApp();
  const a = accountOf(app);
  const s = $derived(a.s);
  const local = $derived(!app.client);
  const founder = $derived(!!s?.builtIn && !!s.signedIn?.founder);
  const member = $derived(!!s?.builtIn && s.signedIn?.provider === 'github' && !!s.signedIn.business);
  let service = $state('');
  let deleting = $state(false);
  let more = $state(false);
  let advanced = $state(false);
  let loaded = $state(false);
  // Read when the part opens (the event keeps it after that).
  $effect(() => {
    void a.load(true).then(() => loaded = true);
  });
  const now = () => Date.now();
  const asks = $derived(s ? s.asks.filter((x) => x.expiresAt > now()) : []);
  $effect(() => {
    if (app.has('github')) void GitHubRow.get();
  });
  // Lumen's relay as the account gives it (JOIN.md), read from this computer's remote state.
  const lr = $derived(app.remote?.lumenRelay);
  const icon = (os?: string) => (os === 'mac' ? 'laptop' : os ? 'monitor' : 'shield');
  // JOIN.md: the request card comes with the first request (not in Account's own code).
  let JoinRequests = $state.raw<typeof import('../../account/JoinRequests.svelte').default | null>(null);
  $effect(() => {
    if (s?.joins?.length && !JoinRequests) void import('../../account/JoinRequests.svelte').then((m) => (JoinRequests = m.default));
  });
  // No service in this build: the address is needed, so Advanced is open.
  const needsAddress = $derived(!!s && !s.service);
  const problem = $derived(s?.problem ? ((s.builtIn && !service.trim() ? WA.builtInProblems[s.problem] : undefined) ?? WA.problems[s.problem] ?? s.problem) : '');
  const clock = (t: number) => new Date(t).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  const day = (t: number) => new Date(t).toLocaleDateString([], { day: 'numeric', month: 'short' });

  function signIn() {
    const typed = service.trim();
    void a.call('account.signin', typed ? { service: typed } : {});
  }
  async function copy(code: string) {
    try {
      await navigator.clipboard?.writeText(code);
      app.say(WA.copied);
    } catch {
      /* no clipboard */
    }
  }
  async function answer(id: string, show: boolean) {
    if (await a.call('account.answer', { id, show }) && show) app.showDevices();
  }
</script>

<div class="acct ac12 ac23">
  {#if !s && !loaded}
    <AccountLoading />
  {:else if !s}
    <div class="emptybox">{WA.noService}</div>
  {:else if s.signingIn}
    <!-- The code step: the code, Copy code and Open GitHub, the wait in one line, Cancel. -->
    <section class="acstep" aria-labelledby="ac-code-h">
      <h4 class="hd" id="ac-code-h">{WA.codeHead}</h4>
      <p class="aclead">{WA.codeLead}</p>
      <div class="acodebox acode" aria-live="polite">
        <b class="code" data-code>{s.signingIn.userCode}</b>
      </div>
      <div class="ackeys">
        <button class="btn out k" onclick={() => copy(s.signingIn!.userCode)}><Icon name="copy" size={14} />{WA.copyCode}</button>
        <!-- Round 26 (Sam's 45): Open GitHub copies the code as it opens the page, so on a phone, where the page is
             another app, the code is there to paste. The page opens in the click's own turn. -->
        <button class="btn pri k acopen" onclick={() => { void copy(s.signingIn!.userCode); openLink(s.signingIn!.verifyAt); }}><Icon name="external-link" size={14} />{WA.openProvider}</button>
      </div>
      <p class="acwait wait" role="status"><span class="acspin" aria-hidden="true"><Icon name="loader-circle" size={14} /></span>{WA.waitingLong}</p>
      <p class="acsmall">{WA.codeUntil(clock(s.signingIn.expiresAt))} {WA.codeHelp.split('. ')[0]}.</p>
      <div class="ackeys"><button class="lk k" onclick={() => a.call('account.signin.cancel', {})}>{WA.cancel}</button></div>
    </section>
  {:else if !s.signedIn}
    <section class="acout" data-find="Lumen account" aria-labelledby="ac-out-h">
      <span class="acface off" aria-hidden="true"><Icon name="user" size={18} /></span>
      <h4 class="hd" id="ac-out-h">{WA.signedOutHead}</h4>
      <p class="aclead awhat">{WA.lead}</p>
      {#if problem}<p class="aprob acprob" role="status"><Icon name="circle-alert" size={14} /><span>{problem}</span></p>{/if}
      <div class="ackeys">
        <button class="btn pri k acgo" disabled={a.busy || (needsAddress && !service.trim())} onclick={signIn}><Icon name="user" size={14} />{WA.signIn}</button>
      </div>
      <p class="acsmall">{WA.promise}</p>
      <div class="acmore">
        <button class="lk k acdisc" aria-expanded={more} aria-controls="ac-more" onclick={() => (more = !more)}><Icon name={more ? 'chevron-down' : 'chevron-right'} size={13} />{WA.more}</button>
        {#if more}<p class="acsmall acwhat" id="ac-more">{WA.what}</p>{/if}
        <button class="lk k acdisc" aria-expanded={advanced || needsAddress} aria-controls="ac-adv" onclick={() => (advanced = !advanced)}><Icon name={advanced || needsAddress ? 'chevron-down' : 'chevron-right'} size={13} />{WA.advanced}</button>
        {#if advanced || needsAddress}
          <div class="acadv" id="ac-adv">
            <label class="lab" for="acct-service">{WA.service}</label>
            <input id="acct-service" class="field" spellcheck="false" autocomplete="off" placeholder={s.service ?? WA.servicePlaceholder} bind:value={service} onkeydown={(e) => { if (e.key === 'Enter' && service.trim()) signIn(); }} />
            <p class="acsmall">{needsAddress ? WA.notBuilt : WA.serviceOwn}{#if s.service && s.builtIn && !needsAddress}{' '}<span class="ell bidi">{WA.serviceBuiltIn(s.service)}</span>{/if}</p>
          </div>
        {/if}
      </div>
    </section>
  {:else}
    <!-- Round 23 (index.html "Account"): the Lumen account in one card: who, with Sign out; this computer in the list;
         Lumen's relay with what the account gives. Lumen never fetches the picture from GitHub: the face is her initial. -->
    <div class="ac32title">
      <h4 class="hd">{WD23.lumenAccount}</h4>
    </div>
    <div class="card ac23card">
      <div class="acwho ac23who">
        <span class="acface" aria-hidden="true">{s.signedIn.login.slice(0, 1).toUpperCase()}</span>
        <span class="aat">
          <b class="ell bidi">{WD23.signedInWith(s.signedIn.login)}</b>
          <small>{#if founder}Lumen Pro · Founder · {/if}{WA.since(day(s.signedIn.since))}</small>
        </span>
        <button class="btn out k" disabled={a.busy} onclick={() => a.call('account.signout', {}, WA.signedOutToast)}>{WA.signOut}</button>
      </div>
    </div>
    <div class="ac32title">
      <h4 class="hd">Sign-in method</h4>
      <button class="lk k" disabled={a.busy} onclick={() => a.call('account.refresh', {})}>Refresh account</button>
    </div>
    <div class="card ac23card">
      <div class="ac32identity">
        <Icon name="user" size={16} />
        <div><b>GitHub · @{s.signedIn.login}</b><small>Used to sign in to Lumen.</small></div>
      </div>
    </div>
    <h4 class="hd">Devices &amp; access</h4>
    <div class="card ac23card">
      {#if local}
        <button class="fl sw k ac23row" role="switch" aria-checked={s.listed} disabled={a.busy} onclick={() => a.call('account.list', { listed: !s.listed })}>
          <Icon name={icon(app.os)} size={18} class={s.listed ? 'on' : 'dim'} />
          <span class="swt"><b>{WD23.inList}</b><span>{WD23.inListLine}</span></span>
          <span class="bx" class:on={s.listed}>{#if s.listed}<Icon name="check" size={10} />{/if}</span>
        </button>
      {:else}
        <div class="fl ac23row">
          <Icon name={icon(app.os)} size={18} class={s.listed ? 'on' : 'dim'} />
          <span class="swt"><b>{s.listed ? WA.listedYes : WA.listedNo}</b><span>{WA.listAtComputer}</span></span>
        </div>
      {/if}
      {#if lr}
        <div class="fl ac23row ac23relay">
          <Icon name="s-cloud" size={18} class={lr.ready === 'yes' && lr.on ? 'on' : 'dim'} />
          <span class="swt"><b>{WD23.relayRow}</b><span>{lr.ready === 'not-included' ? WD23.relayNotIncluded : lr.ready === 'not-built' ? WD23.relayNotBuilt : WD23.relayIncluded}</span></span>
          {#if lr.ready === 'yes'}<span class="cpill" class:ok={lr.on}>{lr.on ? WD23.relayOnChip : WD23.relayOffChip}</span>{/if}
        </div>
      {/if}
    </div>
    {#if problem}<p class="aprob acprob" role="status"><Icon name="circle-alert" size={14} /><span>{problem}</span></p>{/if}

    <!-- JOIN.md: a new phone's request to join, approved here with its six digits. -->
    {#if s.joins?.length && JoinRequests}<JoinRequests />{/if}

    {#if asks.length}
      <h4 class="hd">{WA.asksHead}</h4>
      <div class="card">
        {#each asks as q (q.id)}
          <div class="aask">
            <span class="aat"><b>{WA.ask(q.kind, q.code)}</b><small>{WA.askNote}</small></span>
            {#if local}
              <span class="akeys">
                <button class="btn out k" onclick={() => answer(q.id, false)}>{WA.notNow}</button>
                <button class="btn pri k" onclick={() => answer(q.id, true)}><Icon name="smartphone" size={14} />{WA.showCode}</button>
              </span>
            {:else}<small class="dim">{WA.answerAtComputer}</small>{/if}
          </div>
        {/each}
      </div>
    {/if}

    <h4 class="hd">{WD23.computers(s.computers.length)}</h4>
    <div class="card acomps">
      {#each s.computers as c (c.entryId)}
        <div class="acomp" class:locked={c.locked}>
          <Icon name={icon(c.os)} size={16} class="dim" />
          <span class="aat">
            <b class="ell bidi">{c.locked ? WA.lockedName : c.name}</b>
            <small>{c.locked ? WA.locked : [WA.os[c.os ?? ''] ?? c.os, c.relay ? WA.via(c.relay.address) : WA.noRelay].filter(Boolean).join(' · ')}</small>
          </span>
          {#if c.self}<span class="cpill">{local ? WA.thisOne : WA.phonesComputer}</span>
          {:else if c.joined}<span class="cpill ok">{WA.joined}</span>
          {:else if s.asking?.entryId === c.entryId}
            <span class="akeys"><span class="acodes" data-code>{s.asking.code}</span><button class="btn out k" onclick={() => a.call('account.ask.cancel', {})}>{WA.cancelAsk}</button></span>
          {:else}
            <button class="btn out k" disabled={a.busy} onclick={() => a.call('account.ask', { entryId: c.entryId })}>{WA.askCode}</button>
          {/if}
        </div>
      {:else}
        <p class="snote acnone">{WA.noComputers}</p>
      {/each}
      {#if s.asking}<p class="snote">{WA.asked(s.asking.code)} {WA.askedNote}</p>{/if}
    </div>

    <div class="card account-links">
    {#if app.has('profiles') && !app.guest && s.builtIn && s.signedIn.provider === 'github'}
      <button class="lk k profile-link" onclick={() => app.settingsTab = 'profile'}>Open Profile <Icon name="chevron-right" size={15} /></button>
    {/if}
    <div class="afoot acfoot">
      <button class="lk k" disabled={a.busy} onclick={() => a.call('account.signout', { everywhere: true }, WA.signedOutToast)}>{WA.signOutAll}</button>
      {#if local}<button class="lk red k acdel" disabled={a.busy} onclick={() => (deleting = true)}>{WA.deleteAccount}</button>{/if}
    </div>
    </div>

    <SetAsk bind:open={deleting} title={WA.deleteHead} text={WA.deleteText} yes={WA.deleteYes} onYes={() => void a.call('account.delete', {}, WA.deletedToast)} />
  {/if}

  {#if s && !s.signingIn}
    <Plans {member} {founder} signedIn={!!s.signedIn} relay={lr?.ready === 'yes'} />
  {/if}

  {#if teamViews && member && local && s?.signedIn}
    {@const since = s.signedIn.since}
    {#await teamViews.organization() then Organization}
      {#key since}<Organization.default {since} />{/key}
    {/await}
  {/if}
  {#if (s || loaded) && app.has('github') && GitHubRow.c}
    <!-- GitHub for agents (moved from Devices): GitHub's own row under this pane's heading. -->
    <h4 class="hd ac23gh">{WD23.githubHead}</h4>
    <div class="ac23ghrow"><GitHubRow.c /></div>
  {/if}
</div>

<style>
  .acct.ac12.ac23 { width:100%; max-width: none; }
  .account-links { margin-top:14px; padding:0 14px; }
  .account-links .acfoot { margin:0; padding:0; flex-wrap:wrap; }
  .account-links .acfoot button { min-height:44px; }
  .account-links .profile-link + .acfoot { border-top:1px solid var(--color-line); }
  .profile-link { width:100%; justify-content:space-between; display: inline-flex; align-items: center; gap: 4px; min-height: 44px; }
  .ac32title, .ac32identity { display:flex; align-items:center; gap:10px; }
  .ac32title { justify-content:space-between; flex-wrap:wrap; margin: 14px 0 8px; }
  .ac32title .hd { margin:0; }
  .ac32identity { padding:14px; font-size:13px; overflow-wrap:anywhere; }
  .ac32identity small { display:block; font-size:12.5px; color:var(--color-m1); }
</style>

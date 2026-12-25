<script lang="ts">
  import { onMount } from 'svelte';
  import { useApp } from '../state/context';
  import { openLink } from '../state/link';
  import Icon from '../ui/Icon.svelte';
  import ProfileActivity from './ProfileActivity.svelte';
  import AccountLoading from './AccountLoading.svelte';
  import { activityRange, avatarUrl, bannerCrop, banners, blank, privateStats, sharing, thumbnail, type Command, type Snapshot } from './profile';

  let { since }: { since: number } = $props();
  const app = useApp();
  let snapshot = $state.raw<Snapshot>();
  let avatarInput = $state<HTMLInputElement>();
  let bannerInput = $state<HTMLInputElement>();
  let source = $state.raw<File>();
  let framing = $state<string[]>([]);
  let position = $state(50);
  let outside = $state(false);
  const usageKey = () => 'lumen.profile.outside.' + since;
  let busy = $state(false);
  let error = $state('');
  let mode = $state<'view' | 'edit' | 'share' | 'preview' | 'remove'>('view');
  let draft = $state(blank());
  const advanced = $derived(app.has('profile-sharing'));
  let named = $state(false);
  let live = $state(false);
  let choice = $state(privateStats());
  let hours = $state(24);
  let now = $state(Date.now());
  const range = $derived(snapshot?.activity ? activityRange(snapshot.activity) : '');
  const published = $derived(!!snapshot?.link);
  const person = $derived(mode === 'edit' ? draft : snapshot?.identity);
  const colorKey = () => 'lumen.profile.top.' + since;
  let byAgent = $state(false);
  function changeColors(value: boolean) {
    byAgent = value;
    try { localStorage.setItem(colorKey(), value ? '1' : '0'); } catch { /* Session only */ }
  }
  const visibility = $derived(mode === 'preview' ? sharing(choice) : { total: true, daily: true, agents: true });

  onMount(() => {
    try { byAgent = localStorage.getItem(colorKey()) === '1'; } catch { /* Session only */ }
    try { outside = localStorage.getItem(usageKey()) === '1'; } catch { /* Session only */ }
    void call({ op: 'get' });
  });
  $effect(() => {
    const expires = snapshot?.identity?.expires;
    if (expires && expires > now) {
      const timer = setTimeout(() => now = Date.now(), Math.max(0, Math.min(2_147_483_647, expires - Date.now())));
      return () => clearTimeout(timer);
    }
  });

  async function call(command: Command, include = outside) {
    if (busy) return;
    busy = true;
    error = '';
    try {
      snapshot = await app.engine.call('account.profile', { since, command, ...(include ? { outside: true } : {}) });
      outside = include && !!snapshot.outsideEnabled && !!snapshot.identity;
      try {
        if (outside) localStorage.setItem(usageKey(), '1');
        else localStorage.removeItem(usageKey());
      } catch { /* Session only */ }
      now = Date.now();
      mode = 'view';
      source = undefined;
      draft = blank();
    } catch (e) {
      error = e instanceof Error ? e.message : 'Could not reach Lumen Profiles.';
    } finally {
      busy = false;
    }
  }
  function edit() {
    error = '';
    draft = snapshot?.identity ? { ...snapshot.identity } : blank();
    if (draft.expires <= Date.now()) draft.status = '';
    hours = draft.status ? 0 : 24;
    mode = 'edit';
  }
  async function choose(file?: File) {
    if (!file) return;
    error = '';
    busy = true;
    try {
      draft.avatar = await thumbnail(file);
    } catch (e) {
      error = e instanceof Error ? e.message : 'Could not read that picture.';
    } finally {
      busy = false;
    }
  }
  async function chooseBanner(file?: File, crop = 50) {
    if (!file || busy) return;
    busy = true;
    error = '';
    try {
      const result = await bannerCrop(file, crop);
      draft.bannerImage = result.encoded;
      framing = result.labels;
      source = file;
      position = crop;
    } catch (e) {
      error = e instanceof Error ? e.message : 'Could not read that banner.';
    } finally {
      busy = false;
    }
  }
  function preset(value: typeof banners[number]) {
    source = undefined;
    delete draft.bannerImage;
    draft.banner = value;
    error = '';
  }
  function save(event: SubmitEvent) {
    event.preventDefault();
    const status = draft.status.trim();
    const expires = !status ? 0 : hours ? Date.now() + hours * 3_600_000 : draft.expires;
    if (status && expires <= Date.now()) {
      error = 'Choose a new time for this status to expire.';
      return;
    }
    const identity = { ...draft, name: draft.name.trim(), bio: draft.bio.trim(), status, expires };
    void call({ op: 'save', identity, ...(snapshot?.revision ? { revision: snapshot.revision } : {}) });
  }
  async function copyLink(link: string) {
    try {
      await navigator.clipboard.writeText(link);
      app.say('Profile link copied');
    } catch {
      error = 'Select the link to copy it.';
    }
  }
</script>

{#if !snapshot && !error}
  <AccountLoading profile />
{:else}
<section class="profile" aria-label="Lumen profile">
  <div class="profile-title">
    <h4 class="hd">{mode === 'preview' ? 'Visitor preview' : 'Lumen profile'}</h4>
    {#if mode === 'view'}<button class="btn out k" disabled={busy} onclick={() => call({ op: 'get' })}>Refresh profile</button>{/if}
  </div>
  <div class="card">
    {#if person}
      <div class="cover" aria-hidden="true">
        {#if person.bannerImage}
          <img src={avatarUrl(person.bannerImage)} alt="" />
        {:else}
          <img class="landscape {person.banner}" src="/profile-hills.svg" alt="" />
        {/if}
      </div>
    {/if}
    <div class="inside">
      {#if person}
        <div class="row identity">
          <div class="face">
            {#if person.avatar}<img src={avatarUrl(person.avatar)} alt="" />{:else}{Array.from(person.name)[0]?.toUpperCase() ?? 'L'}{/if}
          </div>
          <div class="identity-text">
            <div class="row name"><strong>{person.name.trim() || 'Your name'}</strong><b>PRO</b></div>
            <small>@{person.handle || 'username'} · {mode === 'preview' ? named ? 'Public by username' : 'Unlisted' : published ? snapshot?.named ? 'Public by username' : 'Unlisted' : 'Private'}</small>
          </div>
          {#if mode !== 'edit' && person.status && person.expires > now && person.status.trim() !== person.bio.trim()}
            <div class="status"><span class="bubble">{person.status}</span>
              {#if mode !== 'preview'}<small>Until {new Date(person.expires).toLocaleString()}</small>{/if}
            </div>
          {/if}
        </div>
        {#if mode !== 'edit' && person.bio}<p class="bio">{person.bio}</p>{/if}
      {/if}
      {#if mode === 'remove'}
        <strong>Delete your profile?</strong>
        <p>This removes the profile, its link and any shared statistics. Your Lumen account and Spending history stay intact.</p>
        <div class="row">
          <button class="btn out k" disabled={busy} onclick={() => call({ op: 'delete', revision: snapshot!.revision! })}>Delete profile</button>
          <button class="btn out k" disabled={busy} onclick={() => mode = 'view'}>Cancel</button>
        </div>
      {:else if !snapshot}
        <!-- Initial load failed. The alert below and Refresh profile stay available. -->
      {:else if !snapshot.pro}
        <p>Profiles are optional and require Lumen Pro. Founder accounts qualify.</p>
        {#if snapshot.revision}<button class="btn out k" onclick={() => mode = 'remove'}>Delete existing profile</button>{/if}
      {:else if mode === 'edit'}
        <form onsubmit={save}>
          <div>
            <strong>Avatar</strong>
            <input hidden aria-label="Profile picture" bind:this={avatarInput} type="file" accept="image/jpeg,image/webp,image/png" disabled={busy}
              onchange={(e) => { void choose(e.currentTarget.files?.[0]); e.currentTarget.value = ''; }} />
            <div class="row avatar-actions">
              <button type="button" class="btn out k" disabled={busy} onclick={() => avatarInput?.click()}>
                <Icon name="image" size={16} />{draft.avatar ? 'Change picture' : 'Choose picture'}
              </button>
              {#if draft.avatar}<button type="button" class="btn out k" disabled={busy} onclick={() => draft.avatar = ''}>Use initial</button>{/if}
            </div>
          </div>
          <div class="banner-tools">
            <strong>Banner</strong>
            <div class="row">
              <input hidden aria-label="Banner image" bind:this={bannerInput} type="file" accept="image/jpeg,image/webp,image/png" disabled={busy}
                onchange={(e) => { void chooseBanner(e.currentTarget.files?.[0]); e.currentTarget.value = ''; }} />
              <button type="button" class="btn out k" disabled={busy} onclick={() => bannerInput?.click()}>
                <Icon name="image" size={16} />{draft.bannerImage ? 'Change banner' : 'Upload banner'}
              </button>
              {#if draft.bannerImage}
                <button type="button" class="btn out k" disabled={busy} onclick={() => preset(draft.banner)}>Remove</button>
              {/if}
            </div>
            {#if source && framing.length}
              <div class="choices crop" role="group" aria-label="Banner framing">
                {#each framing as title, i}
                  <button type="button" disabled={busy} aria-pressed={position === i * 50}
                    onclick={() => chooseBanner(source, i * 50)}>{title}</button>
                {/each}
              </div>
            {/if}
            <div class="choices" role="group" aria-label="Animated banners">
              {#each banners as banner}
                <button type="button" disabled={busy} aria-pressed={!draft.bannerImage && draft.banner === banner} onclick={() => preset(banner)}>
                  <img class={banner} alt="" src="/profile-hills.svg" />
                  {banner[0].toUpperCase() + banner.slice(1)}
                  {#if !draft.bannerImage && draft.banner === banner}<span>✓</span>{/if}
                </button>
              {/each}
            </div>
            <small>JPEG, PNG or WebP up to 8 MB. Only the visible crop is saved.</small>
          </div>
          <label>Display name<input class="field" required maxlength="22" bind:value={draft.name} /></label>
          <label>Username<input class="field" required minlength="3" maxlength="16" pattern={'[a-z0-9_]{3,16}'}
            spellcheck="false" autocapitalize="none" bind:value={draft.handle} />
            <small>3–16 lowercase letters, numbers or underscores</small>
          </label>
          <label>Bio<input class="field" maxlength="90" bind:value={draft.bio} /></label>
          <label>Status<input class="field" maxlength="60" bind:value={draft.status} /></label>
          {#if draft.status.trim()}
            <label>Clear status<select class="field" bind:value={hours}>
              {#if draft.expires}<option value={0}>Keep current expiry</option>{/if}
              <option value={1}>In an hour</option><option value={4}>In four hours</option>
              <option value={24}>In a day</option><option value={168}>In a week</option>
            </select></label>
          {/if}
          <small>{published ? 'Anyone with the link will see these changes. Changing a public username also changes its address.' : 'Your profile is stored on Lumen Relay. Only you can see it until you publish.'}</small>
          <div class="row">
            <button class="btn pri k" disabled={busy || !draft.name.trim()}>{published ? 'Save published changes' : snapshot.identity ? 'Save changes' : 'Create private profile'}</button>
            <button type="button" class="btn out k" disabled={busy} onclick={() => { mode = 'view'; source = undefined; draft = blank(); error = ''; }}>Cancel</button>
          </div>
        </form>
      {:else if !snapshot.identity}
        <strong>Your Lumen Pro profile</strong>
        <p>See your activity across agents. Profiles are off by default and start private.</p>
        <button class="btn pri k" disabled={busy} onclick={edit}>Create private profile</button>
      {:else if mode === 'share'}
        <strong>Choose what to share</strong>
        {#if advanced}
          <label class="option"><input type="radio" name="visibility" value={false} bind:group={named} />Unlisted</label>
          <small>Only people with the random link can visit.</small>
          <label class="option"><input type="radio" name="visibility" value={true} bind:group={named} />Public by username</label>
          <small>Anyone can guess lumen.nnx.fyi/u/{snapshot.identity.handle}. Your existing unlisted link still works.</small>
        {:else}
          <small>Update this computer to enable username links and Live Profiles.</small>
        {/if}
        <p>Anyone with the link can see your profile, including your status. Your chats, projects, computers and costs stay private.</p>
        <label class="option"><input type="checkbox" bind:checked={choice.total} />52-week token total</label>
        {#if !choice.total}
          <small id="total-help">Enable the token total to share daily activity or agent names.</small>
        {:else if range}
          <small>Shared period · {range}</small>
        {/if}
        <label class="option"><input type="checkbox" disabled={!choice.total} aria-describedby={!choice.total ? 'total-help' : undefined} checked={choice.total && choice.daily}
          onchange={(e) => choice.daily = e.currentTarget.checked} />Daily activity, heatmap and streak</label>
        <label class="option"><input type="checkbox" disabled={!choice.total} aria-describedby={!choice.total ? 'total-help' : undefined} checked={choice.total && choice.agents}
          onchange={(e) => choice.agents = e.currentTarget.checked} />Agent names and totals</label>
        {#if snapshot.activity?.top && choice.total && !(choice.agents && choice.daily)}
          <small>Enable both daily activity and agent names to share each day’s top agent.</small>
        {/if}
        {#if choice.total && choice.agents && choice.daily && snapshot.activity?.top}
          <label class="option"><input type="checkbox" bind:checked={choice.top} />Share each day’s top agent and color</label>
        {/if}
        {#if choice.total}<strong>{outside ? 'Includes outside usage from Spending' : 'Lumen replies only'}</strong>{/if}
        {#if advanced}
          <label class="option"><input type="checkbox" disabled={!choice.total} checked={live && choice.total}
            onchange={e => live = e.currentTarget.checked} />Live updates</label>
        {/if}
        {#if live && choice.total}
          <small>This computer checks for changes every minute while online. Visitors see updated statistics automatically. Publishing here replaces any other live source.</small>
        {:else}
          <small>Manual updates. Publish again to refresh statistics.</small>
        {/if}
        <div class="row">
          <button class="btn pri k" onclick={() => mode = 'preview'}>Preview shared profile</button>
          <button class="btn out k" onclick={() => mode = 'view'}>Cancel</button>
        </div>
      {:else}
        {#if mode === 'view'}
          <div class="row">
            <button class="btn out k" data-find="Edit profile" disabled={busy} onclick={edit}>Edit profile</button>
            <button class="btn pri k" data-find="Share profile" disabled={busy} onclick={() => { choice = { ...(snapshot?.sharing ?? privateStats()) }; named = !!snapshot?.named; live = !!snapshot?.live; mode = 'share'; }}>
              {published ? 'Update sharing' : 'Share profile'}
            </button>
          </div>
          {#if snapshot.link}
            {@const link = snapshot.link}
            <div class="shared">
              <div class="row"><Icon name="link" size={16} /><strong>Profile link</strong></div>
              <small>{snapshot.live ? snapshot.liveHere ? 'Live · This computer' : 'Live · Another session' : 'Manual updates'}{snapshot.updated ? ' · Updated ' + new Date(snapshot.updated).toLocaleString() : ''}</small>
              {#if snapshot.live && snapshot.liveOutside}<small>Live statistics include enabled outside history.</small>{/if}
              <input aria-label="Direct link" readonly value={link} onfocus={(e) => e.currentTarget.select()} />
              <div class="row">
                <button class="btn pri k" onclick={() => copyLink(link)}><Icon name="copy" size={15} />Copy link</button>
                <button class="btn out k" onclick={() => openLink(link)}><Icon name="external-link" size={15} />Open link</button>
                <button class="btn out k" disabled={busy} onclick={() => call({ op: 'unpublish', revision: snapshot!.revision! })}>Make private</button>
              </div>
              <small>Making this private disables both links and stops live updates. Publishing by username again reopens that address.</small>
            </div>
          {/if}
          {#if snapshot.outsideEnabled !== undefined}
            <label class="option">
              <input type="checkbox" checked={outside} disabled={busy || !snapshot.outsideEnabled}
                onchange={() => call({ op: 'get' }, !outside)} />
              Include usage outside Lumen
            </label>
            {#if !snapshot.outsideEnabled}<small>Enable outside history in Spending first.</small>
            {:else if outside}<small>Includes reported tokens from available agent histories in Spending. Update sharing to apply this choice to visitors.</small>{/if}
          {/if}
        {/if}
        {#if visibility.total && snapshot.activity}
          <ProfileActivity activity={snapshot.activity} sharing={visibility}
            byAgent={mode === 'preview' ? !!visibility.top : byAgent}
            onColors={mode === 'view' ? changeColors : undefined} />
        {/if}
        {#if mode === 'preview'}
          {#if named}<strong>Public at lumen.nnx.fyi/u/{snapshot.identity?.handle}</strong>{:else}<strong>Unlisted link</strong>{/if}
          <p>Anyone with the link can view this profile. {choice.total ? 'Publishing includes the full 52 weeks, even when viewing a shorter range.' : 'All statistics stay private.'}</p>
          {#if choice.total && range}<small>Preview period · {range}. {live ? 'Live updates from this computer.' : 'Counts refresh when you publish.'} {outside ? 'Includes outside usage.' : 'Lumen replies only.'}</small>{/if}
          <small>Chat apps may keep a snapshot of the link preview after you make the profile private.</small>
          <div class="row">
            <button class="btn pri k" disabled={busy} onclick={() => call({ op: 'publish', revision: snapshot!.revision!, ...sharing(choice), ...(advanced ? { named, live: live && choice.total } : {}) })}>
              {published ? 'Update published profile' : named ? 'Publish by username' : 'Publish by link'}
            </button>
            <button class="btn out k" disabled={busy} onclick={() => mode = 'share'}>Adjust</button>
          </div>
        {:else}
          <button class="btn out k" disabled={busy} onclick={() => mode = 'remove'}>Delete profile</button>
        {/if}
      {/if}
      {#if error}
        <p role="alert">{error}</p>
        {#if mode !== 'view'}<button class="btn out k" disabled={busy} onclick={() => call({ op: 'get' })}>Discard changes and refresh</button>{/if}
      {/if}
    </div>
  </div>
</section>
{/if}

<style>
  .profile { width: 100%; min-width: 0; overflow-wrap: anywhere; }
  @media (prefers-reduced-motion: no-preference) {
    :global(html:not([data-effects=off])) .profile { animation: profile-in 150ms ease-out; }
  }
  @keyframes profile-in { from { opacity: .55; } }
  .profile-title { display: flex; flex-wrap: wrap; gap: 4px 10px; justify-content: space-between; align-items: center; margin: 14px 0 8px; padding-inline-end: 8px; }
  .profile-title .hd { margin: 0; }
  .profile-title button { min-height: 32px; color: var(--color-acc-tx); }
  .profile .card { overflow: hidden; }
  .inside,form,label { display: grid; grid-template-columns: minmax(0,1fr); gap: 10px; }
  .inside { padding: 14px; font-size: 13px; }
  .inside button { justify-self: start; }
  .profile .btn { min-height: 34px; display: inline-flex; align-items: center; gap: 6px; padding: 6px 12px; border-radius: var(--radius-pill); }
  .profile .btn.out { border: 1px solid var(--color-line); background: var(--color-g); color: var(--color-tx); }
  .profile .btn.out:hover { background: var(--color-hov); }
  .avatar-actions { margin-top: 6px; }
  .row.identity { gap: 10px 14px; }
  .bio { line-height: 1.5; }
  .identity-text small { display: block; margin-top: 3px; }
  .identity-text { flex: 1 1 115px; min-width: 0; }
  .identity .name { gap: 3px 7px; }
  .status { display: grid; justify-items: start; gap: 4px; max-width: 100%; min-width: 0; }
  .bubble { background: var(--color-acc-pale); color: var(--color-acc-tx); padding: 7px 13px; border-radius: var(--radius-16); max-width: 100%; }
  .bubble::before { content: ""; display: inline-block; background: currentColor; border-radius: 50%; width: 6px; height: 6px; margin: 0 7px 2px 0; }
  .shared { display: grid; grid-template-columns: minmax(0,1fr); gap: 8px; padding: 12px; background: var(--color-hov); border-radius: var(--radius-12); }
  .shared input { font: 12px var(--font-mono); color: var(--color-m1); text-overflow: ellipsis; background: transparent; }
  @media (pointer: coarse) { .profile .btn, .profile .option { min-height: 44px; } }
  .row,.option { display: flex; align-items: center; gap: 8px; }
  .row { flex-wrap: wrap; }
  label { gap: 4px; font-weight: 600; }
  .option { min-height: 30px; cursor: pointer; }
  input[type=radio], input[type=checkbox] { flex:none; accent-color: var(--color-acc); width: 16px; height: 16px; }
  input:not([type=checkbox],[type=radio]),select { min-width: 0; width: 100%; }
  p { margin: 0; }
  small { font-size: 12px; color: var(--color-m1); font-weight: 400; }
  .name strong { font-size: 18px; line-height: 1.2; }
  .name b { color: var(--color-acc-tx); background: var(--color-acc-pale); font-size: 11px; padding: 2px 6px; border-radius: var(--radius-pill); }
  .face { color: var(--color-tx); position: relative; width: 72px; height: 72px; display: grid; place-items: center; margin-top: -44px; flex: none; align-self: flex-start;
    border: 4px solid var(--color-g); border-radius: var(--radius-pill); overflow: hidden; background: var(--color-acc-pale); font-size: 24px; }
  img { width: 100%; height: 100%; object-fit: cover; }
  .cover { aspect-ratio: 1200/336; overflow: hidden; background: var(--color-acc-pale); }
  .cover img { display: block; }
  .tide { filter: grayscale(.8) sepia(.68) hue-rotate(134deg) saturate(1.8); }
  .dusk { filter: hue-rotate(292deg) brightness(.84); }
  .forest { filter: grayscale(.75) sepia(.75) hue-rotate(82deg) saturate(1.65); }
  .banner-tools { display: grid; gap: 8px; container-type: inline-size; }
  .choices { display: grid; grid-template-columns: repeat(4,minmax(0,1fr)); gap: 6px; }
  .choices button { display: grid; gap: 3px; place-items: center; position: relative; width: 100%; min-width: 0; border: 1px solid var(--color-line); padding: 3px 3px 5px; color: var(--color-m1); font: inherit; font-size: 12px; border-radius: var(--radius-12); }
  .choices button:hover { background: var(--color-hov); }
  .choices button[aria-pressed=true] { color: var(--color-acc-tx); border-color: var(--color-acc); background: var(--color-acc-pale); font-weight: 650; }
  .choices img { height: 38px; border-radius: var(--radius-8); }
  .choices span { position: absolute; inset: 6px 6px auto auto; width: 18px; line-height: 18px; border-radius: 50%; background: var(--color-g); }
  @container (max-width: 287px) { .choices { grid-template-columns: repeat(2,minmax(0,1fr)); } }
  .choices.crop { grid-template-columns: repeat(3,minmax(0,1fr)); }
  .crop button { min-height: 36px; }
  @media (pointer:coarse) { .crop button { min-height: 44px; } }
  @media (prefers-reduced-motion: no-preference) {
    :global(html[data-effects=full]:not([data-look-motion=dissolve])) .landscape { animation: drift 16s ease-in-out infinite alternate; }
  }
  :global(html:is([data-window-away],[data-page-hidden])) .landscape { animation-play-state: paused; }
  @keyframes drift { to { transform: scale(1.06) translateX(-1%); } }
</style>

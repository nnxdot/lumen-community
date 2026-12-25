<script lang="ts">
  import { onMount } from 'svelte';
  import { useApp } from '../../state/context';
  import { accountOf } from '../../account/account.svelte';
  import Profile from '../../account/Profile.svelte';
  import AccountLoading from '../../account/AccountLoading.svelte';

  const app = useApp();
  const account = accountOf(app);
  const current = $derived(account.s);
  let loaded = $state(false);
  onMount(() => {
    void account.load(true).then(() => loaded = true);
  });
</script>

{#if !loaded && !current}
  <AccountLoading profile />
{:else if current?.builtIn && current.signedIn?.provider === 'github' && app.has('profiles') && !app.guest}
  {#key current.signedIn.since}
    <Profile since={current.signedIn.since} />
  {/key}
{:else}
  <section class="profile-access">
    {#if current}
      <div class="sample" aria-label="Example profile">
        <div class="cover"><span>Example</span></div>
        <div class="identity"><span aria-hidden="true">M</span><b>Mira</b> @mira</div>
        <div class="weeks" aria-hidden="true">
          {#each Array(168) as _, i}
            <i style:opacity={0.1 + ((i * 17 + i * i * 13 + Math.floor(i/5)) % 11) * .085}></i>
          {/each}
        </div>
      </div>
      <h3>Your work, in your colors</h3>
      <p>Choose a handle and banner. Share an activity heatmap, favorite agents or just a short bio. Your profile stays private until you publish it.</p>
      <button class="btn pri k" onclick={() => app.settingsTab = 'account'}>Open Account</button>
      <small>Sign in with GitHub on Lumen’s service. Included with Pro and Founder.</small>
    {:else}
      <p>Unable to read your Lumen account.</p>
      <button class="btn out k" onclick={() => app.settingsTab = 'account'}>Open Account</button>
    {/if}
  </section>
{/if}

<style>
  .profile-access { margin:auto; max-width:410px; text-align:center; padding:8px 4px; }
  .sample { max-width:320px; margin:0 auto 26px; border-radius:var(--radius-16); border:1px solid var(--color-rule); background:var(--color-raise); overflow:hidden; }
  .cover { height:64px; padding:10px; background: radial-gradient(ellipse at 22% 160%,var(--color-acc) 0 48%,transparent 49%),radial-gradient(ellipse at 76% 124%,var(--color-acc-tx) 0 52%,transparent 53%),var(--color-acc-pale); text-align:right; }
  .cover span { background:var(--color-raise); border-radius:var(--radius-10); padding:3px 8px; font-size:11px; }
  .identity { display:flex; gap:8px; align-items:center; color:var(--color-m1); padding:6px 16px; font-size:13px; }
  .identity b { color:var(--color-tx); }
  .identity span { display:grid; place-items:center; background:var(--color-acc-pale); color:var(--color-acc-tx); border-radius:50%; height:50px; width:50px; border:3px solid var(--color-raise); margin-top:-25px; font-size:22px; font-weight:650; }
  .weeks { display:grid; grid-template-columns:repeat(24,1fr); gap:3px; padding:10px 16px 16px; }
  .weeks i { aspect-ratio:1; border-radius:var(--radius-3); background:var(--color-acc); }
  h3 { font-size:20px; font-weight:600; }
  .profile-access p,small { color:var(--color-m1); margin:10px auto 18px; font-size:14px; line-height:1.55; }
  .profile-access button { min-height:42px; }
  small {display:block; font-size:12px; max-width:300px;}
</style>

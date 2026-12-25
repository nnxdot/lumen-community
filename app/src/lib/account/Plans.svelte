<script lang="ts">
  import free from './plan-free.svg';
  import pro from './plan-pro.svg';
  import { TEAMS_ENABLED } from '../teams/enabled';
  import business from './plan-business.svg';
  import Icon from '../ui/Icon.svelte';
  import { useApp } from '../state/context';

  let { member, signedIn, relay, founder = false }: { founder?: boolean; member: boolean; signedIn: boolean; relay: boolean } = $props();
  const app = useApp();
  let compare = $state(false);
  let selected = $state(-1);
  // A hidden Business subscription must not be relabeled as Free.
  const currentPlan = $derived.by(() => {
    if (!signedIn) return '';
    if (founder) return TEAMS_ENABLED && member ? 'Pro (Founder) + Business' : 'Pro (Founder)';
    if (member) return TEAMS_ENABLED ? 'Business' : '';
    return 'Free';
  });
  const plans = $derived([
    {
      name: 'Lumen Free', art: free, audience: 'For personal projects',
      features: ['Local agents & threads', 'Same-network pairing', 'Use your own relay'],
      detail: 'Connect nearby devices or bring your own relay. You approve each new device.',
    },
    {
      name: 'Lumen Pro', art: pro, audience: 'For access anywhere',
      features: ['Everything in Free', 'Hosted Lumen Relay', 'Remote access on the go'],
      detail: founder ? 'Your Founder account includes Lumen Pro at no charge, including hosted Lumen Relay.' : relay ? 'Your account already includes Lumen Relay during the preview. Pro billing is not open yet.' : 'Reach your computers away from home with Lumen Relay. Pro billing is not open yet.',
    },
    ...(TEAMS_ENABLED ? [{
      name: 'Lumen Business', art: business, audience: 'For teams',
      features: ['Shared workspaces', 'Team inbox & roles', 'Approval workflows'],
      detail: member ? 'This GitHub account has Business access.' : signedIn ? 'Business is invite-only. Ask the administrator to add your GitHub username, then refresh your account.' : 'Business is invite-only. Sign in with the GitHub account your administrator added.',
    }] : []),
  ]);
</script>

<section class="plans" aria-label="Lumen plans">
  <div class="plans-head" data-find="Plans">
    <strong>Plans{#if currentPlan} · {currentPlan}{/if}</strong>
    <button type="button" class="lk k" aria-expanded={compare} onclick={() => { compare = !compare; selected = -1; }}>{compare ? 'Hide comparison' : 'Compare plans'}</button>
  </div>
  {#if compare}
  <div class="tiers" style:--tier-count={plans.length}>
    {#each plans as p,i}
      {@const current = (i === 2 && member) || (i === 1 && founder) || (i === 0 && !member && !founder)}
      <button type="button" class="tier k" class:current aria-expanded={selected === i}
        onclick={() => { selected = selected === i ? -1 : i; }}>
        <img src={p.art} alt="" />
        {#if current}<span class="badge"><Icon name="check" size={12} />{i === 1 ? 'Founder' : i === 2 ? 'Active' : 'Current'}</span>{/if}
        <span class="copy">
          <strong>{p.name}</strong>
          <span class="who">{p.audience}</span>
          <span class="benefits">
            {#each p.features as item}<span><Icon name="check" size={12}/>{item}</span>{/each}
          </span>
          <span class="more">{selected === i ? 'Close details' : i === 1 && !founder ? 'Explore Pro' : i === 2 && !member ? 'How to join' : 'Plan details'} <Icon name={selected === i ? 'chevron-down' : 'chevron-right'} size={13} /></span>
        </span>
      </button>
    {/each}
  </div>
    <div class="details">
      {#each plans as p,i}
        {#if selected === i}
          <div><b>{p.name}</b><p>{p.detail}</p></div>
        {/if}
      {/each}
      {#if selected === 0 || selected === 1}<button class="lk k" onclick={() => app.showDevices()}>Manage devices</button>{/if}
      <p>Agent subscriptions and usage are separate.</p>
    </div>
  {/if}
</section>

<style>
  .plans { container-type: inline-size; margin: 18px 0 22px; color: var(--color-tx); }
  .plans-head,.more,.benefits > span,.badge { display: flex; align-items: center; gap: 5px; }
  .plans-head { justify-content: space-between; flex-wrap: wrap; margin-bottom: 10px; font-size: 14px; }
  .plans .lk { min-height: 44px; font-size: 12.5px; }
  .tiers { display: grid; grid-template-columns: repeat(var(--tier-count),minmax(0,1fr)); gap: 10px; }
  .tier { --mark: var(--color-green); position: relative; padding: 0; overflow: hidden; display:flex; flex-direction:column; text-align:start; border:1px solid var(--color-rule); border-radius:calc(13px * var(--radius-scale,1)); color:inherit; background: var(--color-s1); }
  .tier:nth-child(2) { --mark: var(--color-acc); }
  .tier:nth-child(3) { --mark: var(--color-amberlab); }
  .tier.current { border-color: var(--mark); }
  .tier:hover,.tier[aria-expanded=true] { background: var(--color-hov); }
  img { width:100%; height:clamp(65px,11cqw,88px); object-fit:cover; }
  .badge { position:absolute; top:7px; left:7px; padding:3px 7px; border-radius:var(--radius-pill); color:var(--color-tx); background:var(--color-s1); font-size:11px; }
  .copy { padding:13px; display:flex; flex-direction:column; flex:1; min-width:0; width:100%; font-size:12px; }
  .copy strong { font-size:15px; font-weight:620; }
  .who,.details { color:var(--color-m1); }
  .benefits { margin: 13px 0 16px; display:grid; gap:6px; }
  .benefits :global(.ic) { color:var(--mark); flex:none; }
  .more { margin-top:auto; font-weight:550; justify-content:center; padding:6px 4px; border:1px solid var(--color-rule); border-radius:var(--radius-btn,8px); }
  .details { display:grid; gap:12px; margin:14px 2px; font-size:13px; line-height:1.5; }
  .details p { margin:0; }
  .details b { color:var(--color-tx); }
  .details button { justify-self:start; }
  @container (max-width: 555px) {
    .tiers { grid-template-columns: 1fr; }
    .tier { flex-direction:row; }
    .copy { margin-left:30%; padding:11px 14px; }
    img { position:absolute; width:30%; height:100%; }
    .benefits { display:none; }
    .more { margin-top:6px; align-self:start; border:0; padding:0; }
    .badge { font-size:10px; gap:1px; left:4px; padding:3px 5px; }
  }
</style>

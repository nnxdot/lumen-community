<script lang="ts">
  // Settings → Devices: GitHub on the computer (PANELS-24, CONNECT-28): signed in and as whom, sign out; or GitHub's
  // device sign-in, run there, its code and page shown here. A phone sees the computer it is paired with.
  import { useApp } from '../../state/context';
  import { WG } from './words-git';
  import SignInCard from './SignInCard.svelte';

  const app = useApp();
  const self = $derived(app.machines.find((m) => m.self));
  const where = $derived(self?.name ?? app.machineName);
</script>

<h4 class="hd">{WG.githubOn(where)}</h4>
<div class="card ggh"><SignInCard {where} settings touch={app.layout !== 'computer'} /></div>

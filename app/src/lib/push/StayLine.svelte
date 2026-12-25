<script lang="ts">
  // Round 15 (lane phone, 8; docs/NOTIFY.md "With the app closed"): on an Android phone, Stay connected is always on.
  // The first time the phone reaches its computer, Android is asked, in order, to show notices and to let Lumen Next
  // run with battery use Unrestricted (Stay.kt, MainActivity.kt). Where she said no, one line at the top of the list
  // says plainly what that means, with the key to ask again and Not now; it shows at most once a session, and goes for
  // the session once she presses either. Settings, Notifications always says it. No timer: the state is read at the
  // start, after the questions and when the app comes back.
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { getShell } from '../shell/index';
  import type { StayShell, StayState } from '../shell/types';
  import { WL } from '../words-links';
  import { staySession } from './stay-session.svelte';
  import './stayline.css';

  const app = useApp();
  let stay = $state.raw<StayShell | null>(null);
  let s = $state.raw<StayState | null>(null);

  async function read() {
    if (!stay) return;
    s = await stay.state().catch(() => s);
  }
  $effect(() => {
    if (app.status !== 'open') return;
    let live = true;
    void getShell().then(async (sh) => {
      if (!live || !sh.stay) return;
      stay = sh.stay;
      await read();
      // The first time ever, once the phone is paired and has reached its computer: Android's own questions.
      if (s?.paired && !s.asked && !staySession.setupRun) {
        staySession.setupRun = true;
        s = await sh.stay.setup().catch(() => s);
      }
    });
    const back = () => document.visibilityState === 'visible' && void read();
    document.addEventListener('visibilitychange', back);
    return () => {
      live = false;
      document.removeEventListener('visibilitychange', back);
    };
  });
  const what = $derived(!s || !s.paired || !s.asked || staySession.done ? null : !s.notices ? 'notices' : !s.unrestricted ? 'battery' : null);
  function ask() {
    const w = what;
    staySession.done = true;
    if (w === 'notices') stay?.openNotices();
    else stay?.openBattery();
  }
</script>

{#if what}
  <div class="stay15" role="status" data-stay-line={what}>
    <Icon name={what === 'notices' ? 'bell' : 'zap'} size={16} />
    <span class="stlw">{what === 'notices' ? WL.lineNotices : WL.lineBattery}</span>
    <span class="stlk">
      <button class="btn out k" onclick={ask}>{what === 'notices' ? WL.noticesKey : WL.batteryKey}</button>
      <button class="btn k stln" onclick={() => (staySession.done = true)}>{WL.notNow}</button>
    </span>
  </div>
{/if}

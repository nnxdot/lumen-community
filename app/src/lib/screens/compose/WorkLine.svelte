<script lang="ts">
  // Round 9 (p1): under a working thread's title on a phone and the Fold, one plain line: a green dot, what the agent
  // does ("Running a command") and for how long ("42s"). It takes the place of the dark pill that cut its own words.
  // Tapped, it opens what the agent does now, with Stop (the pill's sheet); scrolled up, a down arrow, and a tap also
  // takes the thread to its end. Its time is the app's one clock (app.now): no timer of its own.
  import { visibleWait } from '../steps/helper-wait';
  import { sidesOf } from '../side/side.svelte';
  import { useApp } from '../../state/context';
  import { view } from '../../state/head.svelte';
  import Icon from '../../ui/Icon.svelte';
  import { doingNow, sinceBegan } from '../writing';
  import { WSP } from '../../words-speed';
  import { WE } from '../../words-effects';
  import { WT9 } from './words-turn';
  import { WS } from '../../words-steps';
  import { cometColour } from '../../ui/comet';

  let { id, helpers = 0 }: { id: string; helpers?: number } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const wait = $derived(visibleWait(s?.waitingOn, app.detail?.id === id ? app.detail.lastAgent?.steps ?? [] : [], sidesOf(app).byOwner.get(id) ?? []));
  const status = $derived(helpers ? { agents: helpers, since: wait?.since ?? 0 } : wait);
  const name = $derived(app.agentName(s?.agentId));
  // What it only waits on (its sub-agents, a command) or that it may be stuck, as the pill says it (HELPERS.md, lane
  // steps), before what it does now.
  const said = $derived(s?.compacting ? WSP.compacting : WS.pill(name, status, !!s?.quietSince) ?? (doingNow(app, id).starting ? WSP.pillStarting(name) : WE.doing(name, doingNow(app, id).kind)));
  const words = $derived(s?.compacting ? WSP.compacting : WS.pillShort(status, !!s?.quietSince) ?? (doingNow(app, id).starting ? WSP.barStarting : WT9.doing(name, doingNow(app, id).kind)));
  const time = $derived(s?.compacting ? '' : sinceBegan(app, id));
  const away = $derived(view.away === id);
  function press() {
    if (away) view.toEnd?.();
    app.openSheet('writing');
  }
</script>

<button class="wline k" class:helper-count={helpers > 0} aria-expanded={app.sheet === 'writing'} aria-label={away ? `${said}, ${time}. ${WE.pillToEnd}` : `${said}, ${time}`} onclick={press}>
  <span class="wldot wdot" style:--cm={cometColour(s?.agentId, app.isBot(s?.agentId))} aria-hidden="true"></span>
  <span class="ell">{words}</span>{#if time}<span class="wlt num">· {time}</span>{/if}{#if away}<Icon name="arrow-down" size={13} />{/if}
</button>

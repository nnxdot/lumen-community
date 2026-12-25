<script lang="ts">
  // The polish kit's gallery (?kit=1; Next/docs/reports/R4-KIT.md): every shared piece at the sizes POLISH.md gives,
  // on the real tokens, in the page's accent. The checkers read it (contrast in every accent) and the pictures are
  // taken of it; the lanes that follow look here for what each piece looks like. Loaded only with ?kit=1.
  import { useApp } from '../state/context';
  import { ACCENTS, ACCENT_COLOUR, accentNow, applyAccent, type Accent } from '../accent';
  import { ACCESS_LEVELS } from '../protocol/types';
  import { STATE_WORDS, meterTone, type LabelKind } from '../words';
  import AccessChip from '../ui/AccessChip.svelte';
  import AgentIcon from '../ui/AgentIcon.svelte';
  import BotLabel from '../ui/BotLabel.svelte';
  import CountPill from '../ui/CountPill.svelte';
  import DiffSquares from '../ui/DiffSquares.svelte';
  import Icon from '../ui/Icon.svelte';
  import Kbd from '../ui/Kbd.svelte';
  import ListPicture from '../ui/ListPicture.svelte';
  import ProjectIcon from '../ui/ProjectIcon.svelte';
  import StateLabel from '../ui/StateLabel.svelte';
  import { KIT_ICONS } from '../ui/kit-icon-names';

  const app = useApp();
  let accent = $state<Accent>(accentNow());
  const pick = (a: Accent) => {
    accent = a;
    applyAccent(a);
  };
  const KINDS = Object.keys(STATE_WORDS) as LabelKind[];
  const SIZES = [16, 18, 20, 28, 34, 36];
  const BADGES = ['request', 'question', 'review', 'failure', 'done'];
  const agents = $derived(app.agents.filter((a) => !a.bot));
  const bots = $derived(app.agents.filter((a) => a.bot));
  const lumi = $derived(bots[0]);
  const lumiFace = $derived(lumi ? app.face(lumi.id) : undefined);
</script>

<div class="kit" data-kit>
  <h1>The polish kit</h1>
  <p class="sub">Every shared piece of round 4 at its sizes. The accent below changes the whole page.</p>

  <section>
    <h2>The accent (12) and its greys (50)</h2>
    <div class="row" role="radiogroup" aria-label="Accent">
      {#each ACCENTS as a (a)}
        <button class="btn out k" role="radio" aria-checked={accent === a} onclick={() => pick(a)}><span class="dot" style:background={ACCENT_COLOUR[a]}></span>{a}</button>
      {/each}
    </div>
    <div class="row">
      <button class="btn pri k">Main key</button>
      <button class="btn pri allow k">Allow (kept for the request lane)</button>
      <span class="tabs"><button class="on k">Needs you 2</button><button class="k">Changed 5</button></span>
      <span class="chip on">Chosen chip</span>
      <button class="send k" aria-label="Send"><Icon name="arrow-up" size={16} /></button>
    </div>
    <div class="grounds">
      <span style="background:var(--color-ground-side)">Sidebar ground <i>muted</i> <em>third grey</em></span>
      <span style="background:var(--color-ground-list)">List ground <i>muted</i> <em>third grey</em></span>
      <span style="background:var(--color-ground-detail)">Detail ground <i>muted</i> <em>third grey</em></span>
      <span style="background:var(--color-sel)">Selected <i>muted</i> <em>third grey</em></span>
      <span style="background:var(--color-acc-pale);color:var(--color-acc-tx)">Accent as text on its pale tint</span>
      <span style="background:var(--color-acc-ring);color:var(--color-acc-tx)">Accent as text on its ring</span>
    </div>
  </section>

  <section>
    <h2>State labels (1)</h2>
    <div class="row">{#each KINDS as k (k)}<StateLabel kind={k} />{/each}</div>
    <div class="row lines">
      <span><StateLabel kind="request" /><span class="mono">python3 -m unittest test_lumen_relay</span></span>
      <span><StateLabel kind="review" />14 files<span class="ad">+214</span> <span class="rm">−36</span><DiffSquares add={214} del={36} /></span>
    </div>
  </section>

  <section>
    <h2>Project icons (way A)</h2>
    {#each [...app.projects, undefined] as p, i (p?.id ?? 'none' + i)}
      <div class="row">{#each SIZES as s (s)}<ProjectIcon project={p} size={s} />{/each}<span class="cap">{p?.name ?? 'No project'}</span></div>
    {/each}
    <h3>A list row's picture, with each badge, writing, a bot, a phone's, a short list's</h3>
    <div class="row">
      {#each BADGES as bd (bd)}<ListPicture project={app.projects[1]} badge={bd} seed={'k' + bd} />{/each}
      <ListPicture project={app.projects[0]} live seed="kit-live" />
      {#if lumiFace}<ListPicture bot={lumiFace} live seed="kit-bot" />{/if}
      <ListPicture project={app.projects[2]} box={40} badge="review" seed="kit-ph" />
      <ListPicture project={app.projects[0]} box={22} live seed="kit-sm" />
      <ListPicture seed="kit-none" badge="failure" />
    </div>
  </section>

  <section>
    <h2>Agents' marks (37) and bots (way A)</h2>
    {#each agents as a (a.id)}
      <div class="row">{#each [13, 15, 16, 18] as s (s)}<AgentIcon agentId={a.id} size={s} />{/each}<span class="agn"><AgentIcon agentId={a.id} size={13} />{a.name}</span></div>
    {/each}
    <div class="row"><AgentIcon agentId="acp:my-own-agent" size={18} /><span class="cap">An ACP agent added by hand, with no mark: its letter</span></div>
    {#if lumi}<div class="row"><span class="agn">{lumi.name}</span><BotLabel /><span class="cap">a bot keeps its round face</span></div>{/if}
  </section>

  <section>
    <h2>Access levels (8, 48)</h2>
    <div class="row">{#each ACCESS_LEVELS as a (a)}<AccessChip access={a} />{/each}</div>
    <div class="row">{#each ACCESS_LEVELS as a (a)}<AccessChip access={a} on />{/each}</div>
    <div class="row">{#each ACCESS_LEVELS as a (a)}<AccessChip access={a} plain />{/each}</div>
  </section>

  <section>
    <h2>Counts (11), key caps (52), the meter (5), the squares (1)</h2>
    <div class="row"><span>Needs you</span><CountPill n={2} /><span>Changed</span><CountPill n={5} tone="chg" /><span>Inbox</span><CountPill n="99+" /></div>
    <div class="row"><Kbd k="↓" cap /><Kbd k="↑" cap /><span>move</span><Kbd k="Ctrl+Shift+A" cap /><span>allow</span><Kbd k="⌘K" cap /><span>as before:</span><Kbd k="Ctrl+Shift+E" /></div>
    {#each [81, 62, 34, 12] as left (left)}
      <div class="row meter"><span class="mtx-{meterTone(left)}">{left}% left</span><span class="bar"><b class="mt-{meterTone(left)}" style:width="{left}%"></b></span></div>
    {/each}
    <div class="row">{#each [[10, 0], [214, 36], [50, 50], [3, 40], [0, 9]] as [a, d] (a + ':' + d)}<span><span class="ad">+{a}</span> <span class="rm">−{d}</span><DiffSquares add={a} del={d} /></span>{/each}</div>
  </section>

  <section>
    <h2>Colours that say something (3, 4, 13, 31, 42)</h2>
    <div class="code">
      {#each ['', 'var(--color-dadd)', 'var(--color-ddel)'] as g (g)}
        <div style:background={g || 'var(--color-g)'}><span style="color:var(--color-syn-kw)">fun</span> <span style="color:var(--color-syn-call)">backoff</span>(<span style="color:var(--color-syn-type)">Duration</span>, <span style="color:var(--color-syn-num)">30</span>, <span style="color:var(--color-syn-str)">"jitter"</span>) <span style="color:var(--color-m2);font-style:italic">// capped</span></div>
      {/each}
      <div style="background:var(--color-ddel)">val delay = <mark style="background:var(--color-wdel)">1000</mark></div>
      <div style="background:var(--color-dadd)">val delay = <mark style="background:var(--color-wadd)">backoff(attempt)</mark></div>
    </div>
    <div class="cards">
      <div class="tc" style="background:var(--color-askbg);border-color:var(--color-askline);color:var(--color-ask)">A question, in blue</div>
      <div class="tc" style="background:var(--color-amberbg);border-color:var(--color-amberline)"><span style="color:var(--color-amberlab)">Runs in</span> amber card</div>
      <div class="tc" style="background:var(--color-greenbg);border-color:var(--color-greenline);color:var(--color-green)">Ready for review</div>
      <div class="tc" style="background:var(--color-redbg);border-color:var(--color-redline);color:var(--color-red)">It failed</div>
      <div class="tc" style="background:var(--color-saysbg);border-left:3px solid var(--color-saysedge);color:var(--color-saystx)">Codex says</div>
    </div>
  </section>

  <section>
    <h2>Depth (6, 51)</h2>
    <div class="row">
      <div class="liftc lift">A lifted card</div>
      <div class="liftc" style="box-shadow:var(--shadow-row);border:0">The row you are on</div>
      <div class="liftc" style="box-shadow:var(--shadow-usage)">The usage card</div>
    </div>
  </section>

  <section>
    <h2>Icons added for the polish</h2>
    <div class="row icons">{#each KIT_ICONS as n (n)}<span class="ik" title={n}><Icon name={n} size={16} /><small>{n}</small></span>{/each}</div>
  </section>
</div>


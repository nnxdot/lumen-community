<script lang="ts">
  // Settings → Tools (docs/TOOLS.md; round 23 settings, index.html "tools" and polish 17): what threads may do with
  // Lumen as one card (Use Lumen, reaching her other computers, and Bots, whose reach is each bot's own), then her own
  // MCP servers as one list, each with its own picture, whether it started (with its tools and where, or why not and
  // the key that mends it: Sign in…, Edit… or Try again), what it runs and its secrets (kept by the keystore, never
  // shown), the marks of the agents here that get it, its switch and a "…" menu. "Add a server" is the one filled key.
  import './icons-tools';
  import './tools.css';
  import { DropdownMenu } from 'bits-ui';
  import SetAsk from '../screens/settings/SetAsk.svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import Menu from '../ui/Menu.svelte';
  import type { McpServer } from '../protocol/types';
  import { W } from '../words';
  import { WTL } from './words-tools';
  import { agentsFor, asPut, checkAgain, follow, mcp, stateOf, what } from './servers.svelte';
  import AgentPic from '../ui/AgentPic.svelte';
  import { look } from '../look.svelte';
  import { openBots } from '../bots/open';
  import { WRS } from '../screens/settings/words-r23s-rest';
  import './tools-r23s.css';
  import ServerAsk from './ServerAsk.svelte';
  import ReachPart from './ReachPart.svelte';
  import ComputerCard from '../computer/ComputerCard.svelte';

  import SkillsPanel from './SkillsPanel.svelte';
  import SkillRows from './SkillRows.svelte';
  let { skills = false }: { skills?: boolean } = $props();
  let revoking = $state<McpServer | null>(null);
  let revokeOpen = $state(false);
  async function revoke() {
    if (!revoking) return;
    try {
      await app.engine.call('mcp.revoke', { id: revoking.id });
      app.say('Removed saved credentials and disabled the server.');
    } catch (e) { app.fail(e); }
  }
  const app = useApp();
  $effect(() => hasServers ? follow(app) : undefined);
  const useLumen = $derived(app.settings?.threadsUseLumen !== false);
  const hasTools = $derived(!skills && app.has('thread-tools'));
  const hasServers = $derived(app.has('mcp-servers') && (skills || !app.has('mcp-gateway')));
  /** The server being edited (`null` for a new one); `undefined` when the form is shut. */
  let signingIn = $state(false);
  let editing = $state<McpServer | null | undefined>(undefined);
  let removing = $state<McpServer | null>(null);
  let removeOpen = $state(false);

  async function setUse(on: boolean) {
    try {
      await app.engine.call('settings.set', { threadsUseLumen: on });
    } catch (e) {
      app.fail(e);
    }
  }
  async function toggle(s: McpServer) {
    try {
      await app.engine.call('mcp.put', asPut(s, { on: !s.on }));
      app.say(s.on ? WTL.turnedOff(s.name) : WTL.turnedOn(s.name));
    } catch (e) {
      app.fail(e);
    }
  }
  async function remove() {
    const s = removing;
    removeOpen = false;
    if (!s) return;
    try {
      await app.engine.call('mcp.remove', { id: s.id });
      app.say(WTL.removed(s.name));
    } catch (e) {
      app.fail(e);
    }
  }
  const where = (s: McpServer) => (s.projects?.length ? (s.projects.length === 1 ? WRS.onlyIn(app.project(s.projects[0])?.name ?? WRS.projects(1)) : WRS.projects(s.projects.length)) : WRS.everyProject);
  const touch = $derived(app.layout !== 'computer');
  type Act = 'sign-in' | 'edit' | 'again';
  /** Round 23 settings (polish 17): its state in one line (started, its tools and where; or why not, with its key). */
  function stateLine(s: McpServer): { kind: string; text: string; dot?: string; act?: Act } {
    if (!s.on) return { kind: 'off', text: `${WRS.offLine} · ${where(s)}` };
    if (!app.has('mcp-state')) return { kind: 'unknown', text: where(s)[0].toUpperCase() + where(s).slice(1) };
    if (mcp.asking.includes(s.id)) return { kind: 'asking', text: WRS.checking, dot: 'wait' };
    const st = stateOf(s.id);
    if (!st) return { kind: 'unknown', text: `${WRS.notYet} · ${where(s)}`, dot: 'wait' };
    if (st.started) return { kind: 'started', text: [WRS.started, st.tools !== undefined ? WRS.tools(st.tools) : '', where(s)].filter(Boolean).join(' · '), dot: 'ok' };
    const act: Act = st.why === 'sign-in' ? 'sign-in' : st.why === 'no-start' ? 'edit' : 'again';
    return { kind: 'failed', text: `${WRS.didntStart(st.why)} · ${where(s)}`, dot: 'bad', act };
  }
  /** Sign in… and Edit… open the server's form (her token or header is there); Try again asks it again now. */
  function act(s: McpServer, a: Act) {
    if (a === 'again') void checkAgain(app, s.id);
    else { signingIn = a === 'sign-in' && mcp.keystore; editing = s; }
  }
  const picOf = (s: McpServer) => {
    const i = mcp.icons.find((x) => x.server.toLowerCase() === s.name.toLowerCase())?.icon;
    const src = i ? ((look.dark ? i.dark : undefined) ?? i.light ?? null) : null;
    return src && /^data:image\/(png|jpeg|webp|svg\+xml);base64,/.test(src) ? src : null;
  };
  const secrets = (s: McpServer) => [...(s.env ?? []), ...(s.headers ?? [])].filter((v) => v.secret).length;
</script>

<div class="tlp">
  {#if hasTools}
    <h4 class="hd">{WRS.mayHead} · {app.machineName || app.machines.find(m => m.self)?.name || 'This computer'}</h4>
    <div class="card tlmay">
      <button class="srow sw k tlm" role="switch" aria-checked={useLumen} onclick={() => setUse(!useLumen)}>
        <span class="sl">{WRS.useLumen}<small>{useLumen ? WRS.useLumenLine : WRS.useLumenOff}</small></span>
        <span class="bx" class:on={useLumen}>{#if useLumen}<Icon name="check" size={10} />{/if}</span>
      </button>
      <!-- r22-reach: reaching her other computers, under the switch it needs; round 23: in the same card. -->
      {#if useLumen && app.has('reach-computers')}<ReachPart bare />{/if}
      {#if app.has('bots')}
        <div class="srow pkrow tlm">
          <span class="sl">{WRS.bots}<small>{WRS.botsLine}</small></span>
          <button class="btn out k tlbots" onclick={() => openBots(app)}>{WRS.botsKey}</button>
        </div>
      {/if}
    </div>
    <p class="snote out">{WRS.mayNote}</p>
  {/if}

  <!-- r27-computer (item 76): using this computer, off here until she turns it on (drawing 14). -->
  {#if !skills && app.has('computer-use')}<ComputerCard />{/if}

  {#if skills}<SkillsPanel />{/if}
  {#if hasServers}
    <div class="hdr tlh">
      <h4 class="hd">{WTL.serversHead}{mcp.read || mcp.servers.length ? ' · ' + mcp.servers.length : ''}</h4>
      {#if mcp.servers.length}<button class="btn pri k" onclick={() => (editing = null)}><Icon name="plus" size={15} />{WTL.add}</button>{/if}
    </div>
    {#if !mcp.keystore}<p class="snote out tlwarn" role="status"><Icon name="lock" size={14} />{WTL.noKeystore}</p>{/if}
    {#if mcp.servers.length}
      <div class="card tllist">
        {#each mcp.servers as s (s.id)}
          {@const n = secrets(s)}
          {@const line = stateLine(s)}
          {@const pic = picOf(s)}
          {@const gets = agentsFor(s, app.agents)}
          <div class="tlsrv" class:off={!s.on} data-id={s.id} data-state={line.kind}>
            <span class="tlic" aria-hidden="true">{#if pic}<img src={pic} alt="" width="18" height="18" draggable="false" />{:else}<Icon name="tl-wrench" size={16} />{/if}</span>
            <span class="pn">
              <b class="ell mono">{s.name}{s.gateway ? " · Gateway" : ""}</b>
              <span class="tlst" title={stateOf(s.id) ? new Date(stateOf(s.id)!.at).toLocaleString() : undefined}>{#if line.dot}<span class="tldot {line.dot}" aria-hidden="true"></span>{/if}<span class="ell">{line.text}</span></span>
              {#if line.act && touch}<span class="tlact2"><button class="btn out sm k tlact" onclick={() => act(s, line.act!)}>{line.act === 'again' ? WRS.tryAgain : line.act === 'sign-in' ? WRS.signIn : WRS.fixIt}</button></span>{/if}
              {#if s.on}
                <span class="tlst">{s.gateway ? (s.exceptions?.length ?? 0) + ' attached' : gets.map(a => a.name).join(', ') || 'No matching agents'} · {s.projects?.length ? s.projects.length + ' projects' : 'All projects'}</span>
              {/if}
              <span class="ell mono tlcmd" data-tip={what(s)}>{what(s)}{#if n}<span class="tlsec"><Icon name="lock" size={11} />{WTL.secrets(n)}</span>{/if}</span>
            </span>
            <span class="pk">
              {#if line.act && !touch}<button class="btn out sm k tlact" onclick={() => act(s, line.act!)}>{line.act === 'again' ? WRS.tryAgain : line.act === 'sign-in' ? WRS.signIn : WRS.fixIt}</button>{/if}
              {#if s.on && gets.length && !touch}
                <span class="tlwho" role="img" aria-label={WRS.getsIt(gets.map((a) => a.name).join(', '))} data-tip={WRS.getsIt(gets.map((a) => a.name).join(', '))}>
                  {#each gets.slice(0, 5) as a (a.id)}<span class="tlag"><AgentPic agentId={a.id} size={14} /></span>{/each}{#if gets.length > 5}<span class="tlag tlmore2 num">+{gets.length - 5}</span>{/if}
                </span>
              {/if}
              <button class="tlsw sw k" role="switch" aria-checked={s.on} aria-label={WTL.on(s.name)} onclick={() => toggle(s)}><span class="bx" class:on={s.on}>{#if s.on}<Icon name="check" size={10} />{/if}</span></button>
              <Menu label={WTL.more(s.name)} cls="ib k tlmore" tip={WTL.more(s.name)}>
                {#snippet button()}<Icon name="ellipsis" size={16} />{/snippet}
                <DropdownMenu.Item class="pi" onSelect={() => (editing = s)}><Icon name="pencil" size={15} />{WTL.edit}</DropdownMenu.Item>
                {#if app.has('mcp-state') && s.on}<DropdownMenu.Item class="pi" onSelect={() => void checkAgain(app, s.id)}><Icon name="refresh-cw" size={15} />{WRS.tryAgain}</DropdownMenu.Item>{/if}
                {#if skills && mcp.keystore}
                  <DropdownMenu.Item class="pi" onSelect={() => { signingIn = true; editing = s; }}><Icon name="lock" size={15} />{n ? 'Update credentials' : 'Sign in with a key'}</DropdownMenu.Item>
                {/if}
                {#if skills && (n || s.gateway)}
                  <DropdownMenu.Item class="pi red" onSelect={() => { revoking = s; revokeOpen = true; }}>Revoke access</DropdownMenu.Item>
                {/if}
                <DropdownMenu.Separator class="sepr" />
                <DropdownMenu.Item class="pi red" onSelect={() => { removing = s; removeOpen = true; }}><Icon name="minus" size={15} />{WTL.remove}</DropdownMenu.Item>
              </Menu>
            </span>
          </div>
        {/each}
      </div>
      <p class="snote out">{skills ? 'Enable a server to check its health. Gateway tools are available to agents with Lumen tools.' : WRS.serversNote}</p>
    {:else if !mcp.read && skills}
      <SkillRows label="Loading MCP servers…" />
    {:else if mcp.read}
      <div class="card fl proj tlnone">
        <span class="tlic" aria-hidden="true"><Icon name="tl-plug" size={18} /></span>
        <span class="pn"><b>{WTL.none}</b><span class="tlline">{skills ? 'Add a program or HTTP server, then choose a conversation above.' : WTL.noneLine}</span></span>
        <button class="btn pri k" onclick={() => (editing = null)}><Icon name="plus" size={15} />{WTL.add}</button>
      </div>
    {/if}
  {/if}
</div>

{#if editing !== undefined}
  <ServerAsk server={editing} {signingIn} keystore={mcp.keystore} onDone={() => { editing = undefined; signingIn = false; }} />
{/if}

<SetAsk bind:open={revokeOpen} title={`Revoke access to ${revoking?.name ?? ''}?`} text="Lumen will disable this server, clear gateway attachments and forget saved secrets. Stop any active native runs separately. The provider’s token remains valid until you revoke it there." yes="Revoke" onYes={revoke} />
<SetAsk bind:open={removeOpen} title={WTL.removeAsk(removing?.name ?? '')} text={WTL.removeText} yes={WTL.remove} kind="danger" onYes={remove} />

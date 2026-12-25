<script lang="ts">
  // Adding or changing one of her MCP servers (docs/TOOLS.md): its name, how it runs (a program with its command, or an
  // address), its environment or headers (each may be a secret, kept by the keystore and never shown again: a kept
  // one reads "Kept in the keystore", and typing replaces it), and where it is given. What the engine refuses is said
  // in its own words under the fields.
  // The dialog's look is work.css's: linked while it shows, as a file (imported as CSS it was bundled into another
  // file, so the thread's own link to work.css found nothing and every page carried it; lane fix).
  import workCss from '../screens/work.css?url';
  import Ask from '../screens/Ask.svelte';
  import Icon from '../ui/Icon.svelte';
  import { useApp } from '../state/context';
  import { EngineError, type McpServer, type McpServerPut, type McpValue } from '../protocol/types';
  import { WTL } from './words-tools';
  import { words } from './servers.svelte';

  let { server, draft, keystore, signingIn = false, onDone }: { signingIn?: boolean; draft?: McpServerPut; server: McpServer | null; keystore: boolean; onDone: () => void } = $props();
  const app = useApp();
  // svelte-ignore state_referenced_locally
  const s0 = server ?? draft;
  let gateway = $state(s0 ? !!s0.gateway : app.has('mcp-gateway'));
  let name = $state(s0?.name ?? '');
  let how = $state<'stdio' | 'http'>(s0?.transport ?? 'stdio');
  const initialCommand = s0 ? [s0.command?.includes(' ') ? `"${s0.command}"` : s0.command ?? '', ...(s0.args ?? []).map((a) => (/\s/.test(a) ? `"${a}"` : a))].join(' ') : '';
  let command = $state(initialCommand);
  let url = $state(s0?.url ?? '');
  type Row = { key: string; value: string; secret: boolean; kept: boolean };
  const rowsOf = (vs: McpValue[] | undefined): Row[] => (vs ?? []).map((v) => ({ key: v.key, value: v.value ?? '', secret: !!v.secret, kept: !!(v.secret && v.set) }));
  function credentials(kind: 'stdio' | 'http', values?: McpValue[]): Row[] {
    const rows = rowsOf(values);
    if (signingIn && s0?.transport === kind && !rows.some(r => r.secret)) {
      rows.push({ key: kind === 'http' ? 'Authorization' : '', value: '', secret: true, kept: false });
    }
    return rows;
  }
  let env = $state<Row[]>(credentials('stdio', s0?.env));
  let headers = $state<Row[]>(credentials('http', s0?.headers));
  let every = $state(!s0?.projects?.length);
  let picked = $state<string[]>(s0?.projects ?? []);
  let busy = $state(false);
  let error = $state<{ lead: string; text: string } | null>(null);
  let tried = $state(false);

  const rows = $derived(how === 'http' ? headers : env);
  const nameOk = $derived(/^[A-Za-z0-9_-]{1,32}$/.test(name.trim()) && name.trim().toLowerCase() !== 'lumen');
  const runOk = $derived(how === 'http' ? /^https?:\/\/\S+$/.test(url.trim()) : words(command).length > 0);
  const missingSecret = $derived(rows.some(r => r.secret && (!r.key.trim() || (!r.kept && !r.value))));
  const ok = $derived(!missingSecret && nameOk && runOk && (every || picked.length > 0));

  function addRow() {
    const r = { key: '', value: '', secret: signingIn && keystore, kept: false };
    if (how === 'http') headers = [...headers, r];
    else env = [...env, r];
  }
  function dropRow(i: number) {
    if (how === 'http') headers = headers.filter((_, k) => k !== i);
    else env = env.filter((_, k) => k !== i);
  }
  const values = (rs: Row[]): McpValue[] =>
    rs.filter((r) => r.key.trim()).map((r) => (r.secret ? { key: r.key.trim(), secret: true, ...(r.value ? { value: r.value } : {}) } : { key: r.key.trim(), value: r.value }));

  async function save() {
    tried = true;
    if (!ok || busy) return;
    busy = true;
    error = null;
    const [cmd, ...args] = s0?.command && command === initialCommand ? [s0.command, ...(s0.args ?? [])] : words(command);
    try {
      await app.engine.call('mcp.put', {
        ...(s0?.id ? { id: s0.id } : {}),
        ...(app.has('mcp-gateway') ? { gateway } : {}),
        name: name.trim(),
        on: s0?.on ?? !gateway,
        projects: every ? [] : picked,
        transport: how,
        ...(how === 'http' ? { url: url.trim(), headers: values(headers) } : { command: cmd, args, env: values(env) }),
      });
      app.say(WTL.saved(name.trim()));
      onDone();
    } catch (e) {
      error = { lead: WTL.failed, text: e instanceof EngineError ? e.message : String(e) };
    } finally {
      busy = false;
    }
  }
</script>

<svelte:head><link rel="stylesheet" href={workCss} /></svelte:head>

<Ask title={signingIn ? `Sign in to ${s0?.name}` : s0?.id ? WTL.editTitle(s0.name) : draft ? "Review import" : WTL.newTitle} yes={WTL.save} wide {busy} {error} onYes={save} {onDone}>
  <div class="tlf">
    {#if signingIn}
      <p class="hint">Enter the server’s {how === 'http' ? 'sign-in header' : 'environment variable name and key'} below. Lumen keeps secrets in this computer’s keystore.</p>
    {/if}
    <label class="lab" for="tl-name">{WTL.name}</label>
    <input id="tl-name" class="field mono" bind:value={name} autocomplete="off" spellcheck="false" aria-invalid={tried && !nameOk} aria-describedby="tl-name-h" />
    <p class="hint" id="tl-name-h" class:bad={tried && !nameOk}>{tried && !nameOk ? WTL.nameBad : WTL.nameHelp}</p>

    {#if app.has('mcp-gateway')}
      <label class="tick"><input type="checkbox" bind:checked={gateway} />Use Lumen’s gateway</label>
      <p class="hint">{gateway ? 'Only attached conversations can use this server. New servers start off. Enable after review, then attach.' : 'Agents receive the configuration directly for each eligible conversation by default.'}</p>
      {#if s0?.id && !!s0.gateway !== gateway}<p class="hint">Switching delivery resets conversation choices.</p>{/if}
      {#if draft}<p class="hint">Check the program or address and complete missing fields. Import leaves the provider’s files alone.</p>{/if}
    {/if}
    <span class="lab" id="tl-how">{WTL.how}</span>
    <div class="tlhow" role="radiogroup" aria-labelledby="tl-how">
      <button type="button" class="opt k" class:on={how === 'stdio'} role="radio" aria-checked={how === 'stdio'} onclick={() => (how = 'stdio')}><span class="r"></span><span><b>{WTL.program}</b></span><Icon name="terminal" size={15} /></button>
      <button type="button" class="opt k" class:on={how === 'http'} role="radio" aria-checked={how === 'http'} onclick={() => (how = 'http')}><span class="r"></span><span><b>{WTL.address}</b></span><Icon name="globe" size={15} /></button>
    </div>

    {#if how === 'stdio'}
      <label class="lab" for="tl-cmd">{WTL.command}</label>
      <input id="tl-cmd" class="field mono" bind:value={command} placeholder="npx -y @modelcontextprotocol/server-github" autocomplete="off" spellcheck="false" aria-invalid={tried && !runOk} />
      <p class="hint" class:bad={tried && !runOk}>{tried && !runOk ? WTL.commandBad : WTL.commandHelp}</p>
    {:else}
      <label class="lab" for="tl-url">{WTL.url}</label>
      <input id="tl-url" class="field mono" bind:value={url} placeholder="https://mcp.example.com/mcp" autocomplete="off" spellcheck="false" inputmode="url" aria-invalid={tried && !runOk} />
      <p class="hint" class:bad={tried && !runOk}>{tried && !runOk ? WTL.urlBad : WTL.urlHelp}</p>
    {/if}

    {#if how === 'http' && keystore && !rows.some(r => r.key.toLowerCase() === 'authorization')}
      <button type="button" class="btn out k" onclick={() => (headers = [...headers, { key: 'Authorization', value: '', secret: true, kept: false }])}>Add sign-in header</button>
    {/if}
    {#if how === 'http' && rows.some(r => r.key.toLowerCase() === 'authorization')}
      <p class="hint">For a bearer token, enter Bearer followed by a space and your token. Keep Secret checked.</p>
    {/if}
    {#if gateway && s0?.id && (command !== initialCommand || url !== (s0.url ?? '') || how !== s0.transport)}
      <p class="hint">Changing the address or program clears attachments. Enter any saved credentials again.</p>
    {/if}
    <span class="lab">{how === 'http' ? WTL.headersHead : WTL.envHead}</span>
    {#if rows.length}
      <div class="tlvals">
        {#each rows as r, i (i)}
          <div class="tlval">
            <input class="field mono" bind:value={r.key} aria-label="{WTL.key} {i + 1}" placeholder={how === 'http' ? 'Authorization' : 'GITHUB_TOKEN'} autocomplete="off" spellcheck="false" />
            {#if r.secret}
              <input class="field mono" type="password" bind:value={r.value} aria-label="{WTL.value} {i + 1}" placeholder={r.kept ? WTL.secretKept : ''} autocomplete="new-password" spellcheck="false" data-tip={r.kept ? WTL.secretKeptTip : undefined} />
            {:else}
              <input class="field mono" bind:value={r.value} aria-label="{WTL.value} {i + 1}" autocomplete="off" spellcheck="false" />
            {/if}
            <label class="tick tlsec" data-tip={keystore ? undefined : WTL.noKeystore}><input type="checkbox" bind:checked={r.secret} disabled={!keystore && !r.secret} />{WTL.secret}</label>
            <button type="button" class="ib k" aria-label={WTL.removeValue(r.key)} data-tip={WTL.removeValue(r.key)} onclick={() => dropRow(i)}><Icon name="x" size={14} /></button>
          </div>
        {/each}
      </div>
    {/if}
    <button type="button" class="btn out sm k tladd" onclick={addRow}><Icon name="plus" size={14} />{how === 'http' ? WTL.addHeader : WTL.addValue}</button>
    {#if tried && missingSecret}<p class="hint bad">Fill the secret fields or remove the unused rows.</p>{/if}
    {#if !keystore}<p class="hint">{WTL.noKeystore}</p>{:else if rows.some((r) => r.secret)}<p class="hint">{WTL.secretHelp}</p>{/if}

    <span class="lab" id="tl-where">{WTL.where}</span>
    <div class="tlhow" role="radiogroup" aria-labelledby="tl-where">
      <button type="button" class="opt k" class:on={every} role="radio" aria-checked={every} onclick={() => (every = true)}><span class="r"></span><span><b>{WTL.everyProject}</b></span></button>
      <button type="button" class="opt k" class:on={!every} role="radio" aria-checked={!every} onclick={() => (every = false)} disabled={!app.projects.length}><span class="r"></span><span><b>{WTL.wherePick}</b></span></button>
    </div>
    {#if !every}
      <div class="tlprojects">
        {#each app.projects as p (p.id)}
          <label class="tick"><input type="checkbox" value={p.id} bind:group={picked} /><span class="ell bidi">{p.name}</span></label>
        {:else}
          <p class="hint">{WTL.noProjects}</p>
        {/each}
      </div>
    {/if}
    <p class="hint" aria-live="polite">{how === 'http' ? 'HTTP server' : 'Local command'} · {every ? 'All projects' : picked.length + ' selected projects'} · {(s0?.on ?? !gateway) ? 'Enabled on save' : 'Off until enabled'}</p>
    <p class="hint">Only enable servers you trust. A local command runs on {app.machineName || 'this computer'}.</p>
  </div>
</Ask>

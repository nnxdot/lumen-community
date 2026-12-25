<script lang="ts">
  // A project's scripts (SHELL-48, PANELS-25, AGENTS-38; PROJECTS.md): each a name and its whole command, one of them
  // the setup a new worktree runs before its agent starts. What the repository's .lumen/worktree.json suggests is shown
  // apart, and copied in only when she says; nothing runs until it is saved as hers. Saved all at once.
  import { untrack } from 'svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import R9Sheet from '../screens/settings/R9Sheet.svelte';
  import type { ProjectScript } from '../protocol/types';
  import { WPJ } from './words-projects';

  let { id, onClose }: { id: string; onClose: () => void } = $props();
  const app = useApp();
  const project = $derived(app.project(id));
  const mname = $derived(app.machine(project?.machineId)?.name || app.machineName || 'this computer');
  type Row = ProjectScript & { k: number };
  let n = 0;
  let rows = $state<Row[]>(untrack(() => (app.project(id)?.scripts ?? []).map((s) => ({ ...s, k: ++n }))));
  let suggested = $state<ProjectScript[]>([]);
  let busy = $state(false);
  let error = $state('');
  void app.engine.call('project.suggested', { id: untrack(() => id) }).then((r) => (suggested = r.scripts), () => {});
  const fresh = $derived(suggested.filter((s) => !rows.some((r) => r.command.trim() === s.command.trim())));
  const why = $derived.by(() => {
    if (rows.some((r) => !r.command.trim())) return WPJ.needCommand;
    const names = rows.map((r) => r.name.trim().toLowerCase());
    if (names.some((x, i) => !x || names.indexOf(x) !== i)) return WPJ.needNames;
    if (rows.filter((r) => r.setup).length > 1) return WPJ.oneSetup;
    return '';
  });
  function add(s?: ProjectScript) {
    const used = new Set(rows.map((r) => r.name.trim().toLowerCase()));
    let name = s?.name ?? (rows.length ? '' : WPJ.devServer);
    for (let i = 2; name && used.has(name.toLowerCase()); i++) name = `${s?.name ?? 'Script'} ${i}`;
    rows.push({ name, command: s?.command ?? '', setup: !!s?.setup && !rows.some((r) => r.setup), k: ++n });
    error = '';
    if (!s) requestAnimationFrame(() => document.querySelector<HTMLInputElement>(`.pjsc[data-k="${n}"] input`)?.focus());
  }
  function setSetup(k: number, on: boolean) {
    for (const r of rows) r.setup = on ? r.k === k : r.k === k ? false : r.setup;
  }
  async function save(e?: Event) {
    e?.preventDefault();
    if (busy || why) return;
    busy = true;
    error = '';
    try {
      await app.engine.call('project.scripts', { id, scripts: rows.map((r) => ({ name: r.name.trim(), command: r.command.trim(), ...(r.setup ? { setup: true } : {}) })) });
      app.say(WPJ.saved);
      onClose();
    } catch (x) {
      error = x instanceof Error ? x.message : String(x);
    }
    busy = false;
  }
  /** A command's box grows with what it holds, up to eight lines. */
  function grow(node: HTMLTextAreaElement) {
    const fit = () => {
      node.style.height = 'auto';
      node.style.height = `${Math.min(node.scrollHeight + 2, 8 * 19 + 14)}px`;
    };
    fit();
    node.addEventListener('input', fit);
    return { destroy: () => node.removeEventListener('input', fit) };
  }
</script>

<R9Sheet title={WPJ.scriptsOf(project?.name ?? '')} {onClose} wide cls="pjscripts">
  <form onsubmit={save}>
    <p class="pjnote first">{WPJ.scriptsHelp(mname)}</p>
    {#if rows.length}
      <div class="pjlist">
        {#each rows as r (r.k)}
          <div class="pjsc" data-k={r.k}>
            <div class="pjsch">
              <input class="field" aria-label={WPJ.scriptName} placeholder={WPJ.untitled} maxlength="40" autocomplete="off" spellcheck="false" bind:value={r.name} oninput={() => (error = '')} />
              <label class="pjtick k" data-tip={WPJ.setupSub}>
                <input type="checkbox" checked={!!r.setup} onchange={(e) => setSetup(r.k, (e.currentTarget as HTMLInputElement).checked)} />
                <span>{WPJ.setup}</span>
              </label>
              <button type="button" class="ib k" aria-label={WPJ.removeScript(r.name)} data-tip={WPJ.removeScript(r.name)} onclick={() => (rows = rows.filter((x) => x.k !== r.k))}><Icon name="x" size={15} /></button>
            </div>
            <textarea class="field mono pjcmd" aria-label={WPJ.scriptCommand} placeholder={WPJ.scriptCommandPh} rows="1" spellcheck="false" autocapitalize="off" bind:value={r.command} use:grow oninput={() => (error = '')}></textarea>
            {#if r.setup}<small class="pjhelp">{WPJ.setupSub}</small>{/if}
          </div>
        {/each}
      </div>
    {:else}
      <div class="pjempty">{WPJ.noScripts}</div>
    {/if}
    <button type="button" class="btn out sm k pjadd" onclick={() => add()}><Icon name="plus" size={14} />{WPJ.addScript}</button>

    {#if fresh.length}
      <div class="pjsug">
        <div class="pjsugh"><b>{WPJ.suggests}</b><button type="button" class="btn out sm k" onclick={() => fresh.forEach((s) => add(s))}><Icon name="copy" size={14} />{WPJ.useThese}</button></div>
        {#each fresh as s (s.name + s.command)}
          <div class="pjsugr"><span>{s.name}</span><code class="mono wrap">{s.command}</code></div>
        {/each}
        <small class="pjhelp">{WPJ.suggestsHelp}</small>
      </div>
    {/if}
    <p class="pjnote">{WPJ.portHelp}</p>
    {#if error}<p class="pjend failed" role="alert"><Icon name="circle-x" size={16} /><span>{error}</span></p>{/if}
    <div class="row pjkeys">
      <span class="sp"></span>
      <button class="btn out k" type="button" onclick={onClose}>{WPJ.cancel}</button>
      <button class="btn pri k" type="submit" aria-disabled={!!why || busy} aria-busy={busy} data-tip={why || undefined}>{WPJ.save}</button>
    </div>
  </form>
</R9Sheet>

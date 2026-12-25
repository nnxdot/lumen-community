<script lang="ts">
  // Round 18: the theme's details at the end of Make it yours (lane makeit moved them in; lane themeshare made them):
  // who made it, its description, version and licence (each kept as it is left, as the person's own copy of a
  // built-in or someone else's theme, looks.tweak), its credits (filled for the fonts and icon sets Lumen knows), and
  // Share: Export a `.lumen-theme` file, Import one (checked by the same rules as an agent's theme, every problem
  // listed). The fonts and the icon set are FontKeys.svelte and IconTiles.svelte, earlier in the card.
  import Icon from '../ui/Icon.svelte';
  import { useApp } from '../state/context';
  import { getShell, knownShell } from '../shell/index';
  import { looks } from '../theme/looks.svelte';
  import { EXT, fileProblems, fillCredits, shareText, type SharedTheme } from './share';
  import { WSH } from './words';
  import './share.css';

  const app = useApp();
  const touch = $derived(app.layout !== 'computer');
  const shown = $derived(looks.shown.theme as SharedTheme);
  const credits = $derived(fillCredits(shown));
  async function change(f: (t: SharedTheme) => void) {
    try {
      await looks.tweak((t) => f(t as SharedTheme));
    } catch (e) {
      app.fail(e);
    }
  }

  // ---------- about this theme ----------
  let about = $state({ author: '', description: '', version: '', licence: '' });
  let aboutFor = '';
  $effect(() => {
    const id = `${looks.shown.theme.id}:${looks.shown.version}`;
    if (id === aboutFor) return;
    aboutFor = id;
    about = { author: shown.author ?? '', description: shown.description ?? '', version: shown.version ?? '', licence: shown.licence ?? '' };
  });
  type Field = 'author' | 'description' | 'version' | 'licence';
  const fields: { k: Field; label: string; max: number; hint?: string; note?: string; short?: boolean; mono?: boolean }[] = [
    { k: 'author', label: WSH.author, max: 60, hint: WSH.authorHint, note: WSH.authorNote },
    { k: 'description', label: WSH.description, max: 280, hint: WSH.descriptionHint },
    { k: 'version', label: WSH.version, max: 20, hint: '1.0', short: true, mono: true },
    { k: 'licence', label: WSH.licence, max: 40, hint: 'CC-BY-4.0', short: true, mono: true },
  ];
  /** A field is kept as it is left (Enter or moving on); nothing is saved while it is typed. */
  function saveField(k: Field) {
    const v = about[k].trim();
    if (v === (shown[k] ?? '')) return;
    void change((t) => {
      if (v) t[k] = v;
      else delete t[k];
    });
  }

  // ---------- share ----------
  let file = $state<HTMLInputElement | null>(null);
  let problems = $state<string[]>([]);
  async function exportIt() {
    const name = `${shown.id}${EXT}`;
    try {
      if (await (await getShell()).saveFile(name, shareText($state.snapshot(shown) as SharedTheme), 'application/json')) app.say(WSH.exported(name));
    } catch (e) {
      app.fail(e);
    }
  }
  async function imported(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const f = input.files?.[0];
    input.value = '';
    if (!f) return;
    problems = [];
    const text = await f.text();
    const p = await fileProblems(text);
    if (p.length) return void (problems = p);
    try {
      const k = await looks.importText(text);
      app.say(WSH.imported(k.theme.name));
    } catch (er) {
      problems = [er instanceof Error ? er.message : String(er)];
    }
  }
  function open(url: string) {
    if (!/^https:\/\//.test(url)) return;
    if (knownShell) void knownShell.openLink(url);
    else void getShell().then((s) => s.openLink(url));
  }
</script>

<div class="tsh-head" class:touch role="heading" aria-level="5">{WSH.about}{#if looks.shown.builtin}<small>{WSH.builtInNote}</small>{/if}</div>
<div class="tsh-about" class:touch>
  {#each fields as f (f.k)}
    <label class="srow tsh-row tsh-f" class:short={f.short} data-f={f.k}>
      <span class="sl">{f.label}{#if f.note}<small>{f.note}</small>{/if}</span>
      <input class="field" class:mono={f.mono} bind:value={about[f.k]} maxlength={f.max} placeholder={f.hint} autocomplete="off" spellcheck={f.mono ? 'false' : undefined} onchange={() => saveField(f.k)} onkeydown={(e) => e.key === 'Enter' && (e.currentTarget as HTMLInputElement).blur()} />
    </label>
  {/each}
</div>

<!-- Credits moved to Settings → About → Licences, as "This theme" (Sam: "just put these under licenses"). -->

<div class="srow tsh-row tsh-share" class:touch>
  <span class="sl">{WSH.share}</span>
  <span class="tsh-keys">
    <button class="btn out sm k" onclick={exportIt}><Icon name="download" size={14} />{WSH.exportKey}</button>
    <button class="btn out sm k" onclick={() => file?.click()}><Icon name="file-plus" size={14} />{WSH.importKey}</button>
    <input bind:this={file} class="sr" type="file" accept="{EXT},.json,application/json" tabindex="-1" aria-hidden="true" onchange={imported} />
  </span>
</div>
{#if problems.length}
  <div class="tsh-problems" role="alert">
    <p>{WSH.problemsHead(problems.length)}</p>
    <ul>{#each problems as p, i (i)}<li>{p}</li>{/each}</ul>
  </div>
{/if}

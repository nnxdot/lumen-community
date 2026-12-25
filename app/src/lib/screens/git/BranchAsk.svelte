<script lang="ts">
  // Make a branch (PANELS-13): its name, where from (the current branch, or the one open), and whether to switch to
  // it. Git's own words when it refuses.
  import { useApp } from '../../state/context';
  import Ask from '../Ask.svelte';
  import Icon from '../../ui/Icon.svelte';
  import { repoOf } from './repo.svelte';
  import { WG } from './words-git';

  let { from, onDone }: { from?: string; onDone: () => void } = $props();
  const app = useApp();
  const r = repoOf(app);
  let name = $state('');
  let go = $state(!r.branches?.worktree);
  let error = $state<{ lead: string; text: string } | null>(null);
  let busy = $state(false);
  const base = $derived(from ?? r.branches?.branches.find((b) => b.current)?.name ?? 'HEAD');
  const ok = $derived(/^[^\s~^:?*[\\]+$/.test(name.trim()) && !name.trim().startsWith('-') && !name.includes('..'));
  async function yes() {
    busy = true;
    error = null;
    try {
      const n = name.trim();
      await app.engine.call('git.switch', { ...r.place, branch: n, create: true, ...(from ? { from } : {}), ...(go ? {} : { stay: true }) });
      app.say(go ? WG.switched(n) : WG.made(n));
      void r.load('branches', true);
      void r.load('history', true);
      onDone();
    } catch (e) {
      error = { lead: WG.notDone, text: (e as Error)?.message || String(e) };
    } finally {
      busy = false;
    }
  }
</script>

<Ask title={WG.newBranchTitle} yes={WG.make} {busy} disabled={!ok} {error} onYes={yes} {onDone}>
  <label class="gfield"><span>{WG.newBranchName}</span><input class="field mono" bind:value={name} placeholder="fix/the-upload" autocomplete="off" spellcheck="false" /></label>
  <p class="gsmall">{WG.newBranchFrom(base)}</p>
  {#if !r.branches?.worktree}<button type="button" class="gswitch gone k" role="checkbox" aria-checked={go} onclick={() => (go = !go)}><span class="gtick" class:on={go}>{#if go}<Icon name="check" size={11} />{/if}</span><span><b>{WG.newBranchSwitch}</b></span></button>{/if}
</Ask>

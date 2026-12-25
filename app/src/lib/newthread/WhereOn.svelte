<script lang="ts">
  // New thread's joined chip (round 9, polish10-computer p1, Sam's call): where it works and on which computer, one
  // chip. Its menu holds what the two keys held: the project's folder or a worktree of its own (a git project), and
  // with No project and more than one computer in her set, the computers (one that can't be reached is off, with why).
  // With neither choice it is a still label naming the computer (a project's thread runs on its project's computer).
  import { DropdownMenu } from 'bits-ui';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import Menu from '../ui/Menu.svelte';
  import { WC } from '../words-compose';
  import { WW } from '../words-work';
  import { WSET, memberOf } from '../words-set';
  import { WN } from '../words-newthread';
  import type { Machine } from '../protocol/types';

  const app = useApp();
  const n = $derived(app.newThread);
  const self = $derived(app.machines.find((m) => m.self));
  const project = $derived(app.project(n?.projectId));
  const choice = $derived(!!app.set && app.machines.length > 1 && !project);
  const where = $derived(app.has('worktrees') && !!project?.isGit);
  const onId = $derived(project?.machineId ?? n?.machineId ?? self?.id);
  const on = $derived(app.machines.find((m) => m.id === onId) ?? self);
  const icon = (m: Machine) => (m.self ? 'monitor' : m.os === 'linux' ? 'server' : 'laptop');
  // Round 14 (Sam's 8): the project's folder is the usual case, so the key names only the computer; a worktree of its
  // own is said ("Mac mini · own worktree"). The menu still says which of the two it is.
  const whereWord = $derived(!project ? '' : where && n?.worktree ? WN.ownWorktree : '');
  const label = $derived(on ? WN.whereOn(on.name, whereWord) : whereWord);
  function pickOn(id: string) {
    if (app.newThread) app.newThread = { ...app.newThread, machineId: id === self?.id ? undefined : id };
  }
  const setWhere = (worktree: boolean) => app.newThread && (app.newThread = { ...app.newThread, worktree });
</script>

{#if on && (where || choice)}
  <Menu label={WN.whereOnKey(label)} tip={choice ? WC.onWhy : WW.where} cls="ntk k ntwh" align="start">
    {#snippet button()}<Icon name={n?.worktree && where ? 'git-branch' : icon(on)} size={15} /><span class="ell bidi">{label}</span><Icon name="chevron-down" size={13} class="chev" />{/snippet}
    {#if where && n}
      <div class="mh">{WN.whereHead}</div>
      <DropdownMenu.Item class="pi lvrow" onSelect={() => setWhere(false)}><Icon name="folder" /><span class="lvw"><b class="lvn">{WC.inFolder}</b><span class="lvl">{WC.inFolderLine}</span></span>{#if !n.worktree}<Icon name="check" size={14} class="tick" />{/if}</DropdownMenu.Item>
      <DropdownMenu.Item class="pi lvrow" onSelect={() => setWhere(true)}><Icon name="git-branch" /><span class="lvw"><b class="lvn">{WC.inWorktree}</b><span class="lvl">{WW.worktreeHint}</span></span>{#if n.worktree}<Icon name="check" size={14} class="tick" />{/if}</DropdownMenu.Item>
    {/if}
    {#if choice}
      {#if where}<DropdownMenu.Separator class="sepr" />{/if}
      <div class="mh">{WN.onHead}</div>
      {#each app.machines as m (m.id)}
        {@const why = m.self || m.online ? '' : WSET.machine(m, memberOf(app.set, m.id))}
        <DropdownMenu.Item class="pi" disabled={!!why} data-machine={m.id} onSelect={() => !why && pickOn(m.id)}>
          <Icon name={icon(m)} /><span class="ell bidi">{m.name}</span><span class="sp"></span>
          {#if why}<span class="mq">{why}</span>{/if}
          {#if m.id === on.id}<Icon name="check" size={14} class="tick" />{/if}
        </DropdownMenu.Item>
      {/each}
    {/if}
  </Menu>
{:else if on}
  <span class="ntk still" data-tip={WC.machine(on.name)}><Icon name={icon(on)} size={15} /><span class="ell bidi">{label}</span></span>
{/if}

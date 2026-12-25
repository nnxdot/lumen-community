<script lang="ts">
  import { DropdownMenu } from 'bits-ui';
  import { useApp } from '../../state/context';
  import ProjectIcon from '../../ui/ProjectIcon.svelte';
  import Icon from '../../ui/Icon.svelte';
  import Menu from '../../ui/Menu.svelte';
  import { W } from '../../words';
  import { WC } from '../../words-compose';
  import WhereOn from '../../newthread/WhereOn.svelte';
  import { WN } from '../../words-newthread';
  import { canMakeProject, newProjectFromNew } from '../../newthread/new-project';
  const app = useApp();
  const n = $derived(app.newThread);
  const project = $derived(app.project(n?.projectId));
  const branch = $derived(project?.isGit && !n?.worktree ? project.branch : undefined);
  const scope = $derived([project?.name ?? W.noProject, branch].filter(Boolean).join(' · '));
</script>

  {#if n}
    <div class="ntc places41" role="group" aria-label={WC.choices}>
      <!-- Round 22 (Sam): New project… last, also with no project yet (where this engine can make one). -->
      {#if app.projects.length || canMakeProject(app)}
        <Menu label={WC.project(scope)} cls="ntk k ntpj" align="start">
          {#snippet button()}{#if project}<ProjectIcon {project} size={16} />{:else}<Icon name="folder" size={15} />{/if}<span class="ell bidi">{project?.name ?? W.noProject}</span>{#if branch}<span class="ell mono branch-name">{branch}</span>{/if}<Icon name="chevron-down" size={13} class="chev" />{/snippet}
          {#if branch}<div class="mh bidi">{scope}</div>{/if}
          <!-- r14 (item 4): No project first, so 40 projects never push it out of reach below the window. -->
          <DropdownMenu.Item class="pi" onSelect={() => app.pickProject(undefined)}><Icon name="folder" />{W.noProject}<span class="sp"></span>{#if !n.projectId}<Icon name="check" size={14} class="tick" />{/if}</DropdownMenu.Item>
          <DropdownMenu.Separator class="sepr" />
          {#each app.projects as p (p.id)}
            <DropdownMenu.Item class="pi" onSelect={() => app.pickProject(p.id)}><ProjectIcon project={p} size={16} /><span class="ell bidi">{p.name}</span><span class="sp"></span>{#if n.projectId === p.id}<Icon name="check" size={14} class="tick" />{/if}</DropdownMenu.Item>
          {/each}
          {#if canMakeProject(app)}
            {#if app.projects.length}<DropdownMenu.Separator class="sepr" />{/if}
            <DropdownMenu.Item class="pi ntnewp" onSelect={() => newProjectFromNew(app)}><Icon name="folder-plus" />{WN.newProject}</DropdownMenu.Item>
          {/if}
        </Menu>
      {:else}
        <span class="ntk still"><Icon name="folder" size={15} />{W.noProject}</span>
      {/if}
      <WhereOn />
    </div>
  {/if}

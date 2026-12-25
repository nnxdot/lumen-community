<script lang="ts">
  // r11-more: a schedule's project as one key, not a row of a chip for every project ("this could be like 20
  // machines", and 50 projects). It opens a menu drawn as the composer's (the model's menu: `.pop.mmenu`), with the
  // projects' marks and names, No project at the end, and a find field once there are more than eight. The arrow keys
  // move through it (compose/nav.ts), Enter picks, Esc closes. The list's own project picker (places/ProjectPicker)
  // chooses what the list shows, so it is not this one; this is New thread's project key in a menu that scrolls.
  import { Popover } from 'bits-ui';
  import { tick } from 'svelte';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import ProjectIcon from '../ui/ProjectIcon.svelte';
  import { byKey } from '../ui/input';
  import { W } from '../words';
  import { WC } from '../words-compose';
  import { focusChosen, menuKeys } from '../screens/compose/nav';
  import { WSM } from './words-sched-more';

  let { projectId, onPick }: { projectId: string | undefined; onPick: (id: string | undefined) => void } = $props();
  const app = useApp();
  let open = $state(false);
  let q = $state('');
  let root: HTMLElement | null = $state(null);
  const project = $derived(app.project(projectId));
  const many = $derived(app.projects.length > 8);
  const list = $derived.by(() => {
    const t = q.trim().toLowerCase();
    return t ? app.projects.filter((p) => p.name.toLowerCase().includes(t)) : app.projects;
  });
  $effect(() => {
    if (open) q = '';
  });
  function pick(id: string | undefined) {
    onPick(id);
    open = false;
  }
</script>

<Popover.Root bind:open>
  <Popover.Trigger class="ntk schpk k" aria-label={WC.project(project?.name ?? W.noProject)} aria-haspopup="dialog">
    {#if project}<ProjectIcon {project} size={16} />{:else}<Icon name="folder" size={15} />{/if}<span class="ell bidi">{project?.name ?? W.noProject}</span><Icon name="chevron-down" size={13} class="chev" />
  </Popover.Trigger>
  <Popover.Portal>
    <Popover.Content
      class={byKey() ? 'pop mmenu still' : 'pop mmenu'}
      side="bottom"
      align="start"
      sideOffset={6}
      collisionPadding={8}
      aria-label={W.project}
      bind:ref={root}
      onOpenAutoFocus={(e) => {
        e.preventDefault();
        void tick().then(() => focusChosen(root));
      }}
      onkeydown={(e) => menuKeys(e, root)}
    >
      {#if many}
        <label class="mfind">
          <Icon name="search" size={14} />
          <input bind:value={q} type="search" placeholder={WSM.findProject} aria-label={WSM.findProject} spellcheck="false" autocomplete="off" data-mi data-first />
        </label>
      {/if}
      <div role="radiogroup" aria-label={W.project}>
        {#each list as p (p.id)}
          <button type="button" class="pi k" data-mi role="radio" aria-checked={p.id === projectId} onclick={() => pick(p.id)}>
            <ProjectIcon project={p} size={16} /><span class="ell bidi">{p.name}</span><span class="sp"></span>
            {#if p.id === projectId}<Icon name="check" size={14} class="tick" />{/if}
          </button>
        {:else}
          <p class="mnone">{WSM.noProjectFound}</p>
        {/each}
        {#if !q.trim()}
          <div class="sepr"></div>
          <button type="button" class="pi k" data-mi role="radio" aria-checked={!projectId} onclick={() => pick(undefined)}>
            <Icon name="folder" size={15} /><span class="ell">{W.noProject}</span><span class="sp"></span>
            {#if !projectId}<Icon name="check" size={14} class="tick" />{/if}
          </button>
        {/if}
      </div>
    </Popover.Content>
  </Popover.Portal>
</Popover.Root>

<script lang="ts">
  import { fields, toggleField, type Field } from '../thread/fields.svelte';
  import Icon from '../../ui/Icon.svelte';
  const names: Record<Field, string> = {
    project: 'Project', state: 'Status', agent: 'Agent', model: 'Model and effort',
    machine: 'Computer', branch: 'Branch', pr: 'Pull request', tags: 'Tags',
  };
  const keys = Object.keys(names) as Field[];
</script>

<h4 class="hd">Show in thread header</h4>
<div class="card fields">
  {#each keys as k}
    <button class="k" role="switch" aria-checked={fields[k]} onclick={() => toggleField(k)}>
      {#if fields[k]}<Icon name="check" size={14} />{/if}{names[k]}
    </button>
  {/each}
</div>
<style>
  .fields { display: flex; flex-wrap: wrap; gap: 8px; padding: 12px; }
  button { position: relative; display: inline-flex; align-items: center; gap: 4px; padding: 0 9px; min-height: 36px; font-size: 13px; border-radius: var(--radius-8); color: var(--color-m1); border: 1px solid var(--color-line); }
  button[aria-checked=true] { color: var(--color-acc-tx); background: var(--color-acc-pale); border-color: color-mix(in srgb, var(--color-acc) 30%, var(--color-rule)); }
  button::after { content: ''; position: absolute; inset: -4px 0; }
  button:hover { border-color: var(--color-acc); }
</style>

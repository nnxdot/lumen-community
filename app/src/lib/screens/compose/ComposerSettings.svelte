<script lang="ts">
  import { Dialog } from 'bits-ui';
  import DialogHead from '../../ui/DialogHead.svelte';
  import { useApp } from '../../state/context';
  import { options, setOption, aiLabel, aiHint } from './writing-options.svelte';
  import { promptLink } from './prompt-link';

  let { text, repo, model, done, wrap, selected }: {
    text: string; repo?: string; model?: string; done: () => void;
    wrap: (kind: 'terminal' | 'code') => void; selected: boolean;
  } = $props();
  const app = useApp();
  let withRepo = $state(false);
  let withModel = $state(false);
  const link = $derived(promptLink({ text, repo: withRepo ? repo : undefined, model: withModel ? model : undefined }));
  async function copy() {
    if (!link) return;
    try {
      await navigator.clipboard.writeText(link);
      app.say('Prompt link copied');
      done();
    } catch {
      app.warn('Could not copy the link. Check clipboard permissions.');
    }
  }
</script>

<Dialog.Root open onOpenChange={open => !open && done()}>
  <Dialog.Portal>
    <Dialog.Overlay class="scrim" />
    <Dialog.Content class="dialog ask" aria-describedby={undefined}>
      <DialogHead title="Composer" />
      <div class="choices">
        <label><input type="checkbox" checked={options.undo} onchange={e => setOption('undo', e.currentTarget.checked)} /> Undo send for five seconds</label>
        <small>Editing or leaving the draft cancels a pending send.</small>
        <label><input type="checkbox" checked={options.predict} onchange={e => setOption('predict', e.currentTarget.checked)} /> Suggest a follow-up</label>
        <small>Press Tab or →, or tap faded text on mobile. Escape dismisses it. Suggestions are local unless you enable AI.</small>
        <label><input type="checkbox" checked={options.aiPredict} onchange={e => setOption('aiPredict', e.currentTarget.checked)} /> {aiLabel}</label>
        <small>{aiHint}</small>
        <label><input type="checkbox" checked={options.rich} onchange={e => setOption('rich', e.currentTarget.checked)} /> Style Markdown as you type</label>
        <b>Inline context</b>
        <small>Select pasted text to turn it into a block. Drag its inline handle or press the handle to move it to the cursor.</small>
        <div class="prompt-actions">
          <button class="btn out k" disabled={!selected} onclick={() => wrap('terminal')}>Terminal excerpt</button>
          <button class="btn out k" disabled={!selected} onclick={() => wrap('code')}>Selected code</button>
        </div>
        <b>Share a prompt</b>
        <small>Anyone with the link can read your draft text, including pasted content and names. Check it for private information. Attachments and access permissions stay here.</small>
        {#if repo}<label><input type="checkbox" bind:checked={withRepo} /> Include {repo}</label>{/if}
        {#if model}<label><input type="checkbox" bind:checked={withModel} /> Include {model}</label>{/if}
        {#if text.trim() && !link}<small>Shorten the prompt or remove thread links and unsupported characters.</small>{/if}
        <div class="prompt-actions">
          <button class="btn out k" onclick={done}>Close</button>
          <button class="btn pri k" disabled={!link} onclick={copy}>Copy prompt link</button>
        </div>
      </div>
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>
<style>
  .choices { display: grid; gap: 9px; overflow: auto; max-height: 68dvh; padding: 3px; }
  label { display: flex; gap: 8px; align-items: center; cursor: pointer; overflow-wrap: anywhere; }
  input { accent-color: var(--color-acc); }
  small { color: var(--color-m1); font-size: 13px; line-height: 1.45; }
  b { margin-top: 8px; }
  .prompt-actions { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 8px; padding-block: 4px; }
</style>

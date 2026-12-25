<script lang="ts">
  // Undo This Turn, asked first (the current Lumen's `undoTurnOffer`): what goes and what stays, each on a line with
  // its tag, the files first. Ask.svelte draws the dialog (a sheet on a phone).
  import './undo.css';
  import Ask from '../screens/Ask.svelte';
  import Retained from '../screens/thread/Retained.svelte';
  import type { Entry } from '../protocol/types';
  import type { TurnStart } from './key.svelte';
  import { WUA } from './words-ask';
  import { offer, undoTurn } from './undo.svelte';
  import { useApp } from '../state/context';

  let { id, prompt, entries, onDone }: { id: string; prompt: TurnStart; entries: Entry[]; onDone: () => void } = $props();
  const app = useApp();
  const agent = $derived(app.agentName(app.shells.get(id)?.agentId));
  const o = $derived(offer(entries, prompt));
  const lines = $derived(
    [
      { goes: o.files === 'restored', text: o.files === 'restored' ? WUA.filesGo : o.files === 'elsewhere' ? WUA.filesElsewhere : WUA.filesNone },
      { goes: true, text: WUA.turnsGo(o.later, agent) },
      { goes: false, text: WUA.kept },
      ...(prompt.type === 'user' && prompt.text.trim() ? [{ goes: false, text: WUA.prompt }] : []),
    ],
  );
</script>

<Ask title={WUA.askTitle} yes={WUA.key} onYes={() => { const [tid, pid] = [id, prompt.id]; onDone(); void undoTurn(app, tid, pid); }} {onDone}>
  <Retained {id} before={prompt.id} />
  <ul class="ut-lines" aria-label={WUA.askTitle}>
    {#each lines as l (l.text)}
      <li class:go={l.goes}>
        <span class="ut-tag">{l.goes ? WUA.goes : WUA.stays}</span>
        <span class="ut-text">{l.text}</span>
      </li>
    {/each}
  </ul>
</Ask>

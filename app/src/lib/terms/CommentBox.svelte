<script lang="ts">
  // r17-terms: what a guest has where the owner has the message box: a comment for the owner, never a message to an
  // agent (SET.md, "A guest"). Enter sends; Shift+Enter is a new line.
  import { useApp } from '../state/context';
  import { EngineError } from '../protocol/types';
  import { WT } from './words-terms';
  import './terms.css';

  let { id }: { id: string } = $props();
  const app = useApp();
  let text = $state('');
  let busy = $state(false);
  async function send() {
    const t = text.trim();
    if (!t || busy) return;
    busy = true;
    try {
      await app.engine.call('thread.comment', { id, text: t });
      text = '';
      app.say(WT.commented);
    } catch (err) {
      app.say(err instanceof EngineError ? err.message : String(err));
    } finally {
      busy = false;
    }
  }
  function key(ev: KeyboardEvent) {
    if (ev.key === 'Enter' && !ev.shiftKey && !ev.isComposing) {
      ev.preventDefault();
      void send();
    }
  }
</script>

<div class="tcb" data-comment-box>
  <p class="tcbl"><b>{app.guest?.threadId ? 'Guest · One conversation' : 'Guest · Watch & comment'}</b> {WT.onlyOwner(app.guest?.owner ?? 'the owner')}</p>
  <div class="tcbr">
    <textarea class="field" rows="1" bind:value={text} onkeydown={key} disabled={busy} placeholder={WT.commentPh} aria-label={WT.commentLabel}></textarea>
    <button class="btn pri k" onclick={send} aria-disabled={busy || !text.trim()}>{WT.comment}</button>
  </div>
</div>

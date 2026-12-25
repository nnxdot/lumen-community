import { splitReply, withReply, type InlineReply } from './inline-reply';
import type { App } from './app.svelte';

// A kept view needs the words immediately, even while the engine is still saving them.
// Only unfinished saves need to outlive eviction from the view cache.
export class ThreadDraft {
  text = $state('');
  reply = $state.raw<InlineReply>();
  revealReply?: (reply: InlineReply) => void;
  setReply(reply?: InlineReply) {
    this.reply = reply;
    this.edit(this.text, true);
  }

  private revision = 0;
  private dirty = false;
  // An engine can be on another computer. Once a draft contains dictated
  // words, keep it in this device's view cache through edits and reconnects.
  private dictated = false;
  private timer?: ReturnType<typeof setTimeout>;
  private writing = false;
  private sending = false;

  private app: App;
  private id: string;
  constructor(app: App, id: string) {
    this.app = app;
    this.id = id;
  }

  // Capture before thread.open. Its answer can predate a save even if the save finishes first.
  get version() {
    return this.dirty ? -1 : this.revision;
  }

  restore(text: string | undefined, version: number) {
    if (version !== this.revision) return;
    const saved = splitReply(text ?? '');
    this.text = saved.text;
    this.reply = saved.reply;
  }

  private change(text: string) {
    this.text = text;
    this.revision++;
    this.dirty = true;
    this.app.pendingDrafts.set(this.id, this);
    clearTimeout(this.timer);
    this.timer = undefined;
  }

  edit(text: string, immediate = false, dictated = false) {
    this.dictated = !!text && (this.dictated || dictated);
    this.change(text);
    this.sending = false;
    if (this.dictated) return;
    if (immediate) void this.write();
    else this.timer = setTimeout(() => {
      this.timer = undefined;
      void this.write();
    }, 700);
  }

  // Hide the sent words locally while the request runs. A later edit wins even if the
  // old request fails, or the user has switched away and reopened this thread.
  async send(previous: string, submit: () => Promise<boolean>, keepReply = false) {
    const reply = this.reply;
    if (!keepReply) this.reply = undefined;
    const dictated = this.dictated;
    this.dictated = false;
    this.change('');
    this.sending = true;
    const revision = this.revision;
    let ok = false;
    try {
      ok = await submit();
      return ok;
    } finally {
      if (this.revision === revision) {
        if (!ok) this.reply = reply;
        this.edit(ok ? '' : previous, true, dictated);
      }
    }
  }

  // A paired device can lose its connection after sending but before saving
  // the clear. Retry that write on reconnect before accepting the old draft.
  reconnect() {
    if (this.dirty && !this.timer && !this.sending) void this.write();
  }

  // Never let a slow write finish after a newer edit or clear on the same thread.
  private async write() {
    if (this.writing || this.dictated) return;
    this.writing = true;
    const revision = this.revision;
    try {
      await this.app.engine.threadUpdate({ id: this.id, draft: withReply(this.text, this.reply) });
      if (revision === this.revision) this.dirty = false;
    } catch {
      // Keep the unsaved words in the view while the engine is unreachable.
    } finally {
      this.writing = false;
      if (revision !== this.revision) {
        if (!this.timer && !this.sending) void this.write();
      } else if (!this.dirty || this.app.status === 'open') {
        this.app.pendingDrafts.delete(this.id);
      }
    }
  }
}

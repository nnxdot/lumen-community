// Round 25 (lane draft): what New thread's page does with its draft while it shows (the computer's NewThreadPane, the
// phone's and Fold's NewPage). Every change to its words, choices or files is kept under its key at once
// (state/drafts.svelte.ts): words or a file make it a draft in the lists, none take it out. A draft opened again after a
// restart gets its finished files back in the box.
import { imageFormat, marker } from '../screens/compose/image-references';
import type { App } from '../state/app.svelte';
import { work, type Draft } from '../state/work.svelte';
import { boxKey, findDraft, isSending, syncDraft } from '../state/drafts.svelte';

export function keepDraft(app: App) {
  const wk = work(app);
  // A draft's files come back into its box after a restart. An existing empty box means the last file was removed.
  $effect(() => {
    const key = app.newKey;
    const d = findDraft(key);
    if (!key || !d?.atts?.length || wk.drafts.has(boxKey(key))) return;
    let images = 0;
    const list: Draft[] = d.atts.map((a) => {
      const x: Draft = $state({ key: Math.random().toString(36).slice(2), name: a.name, mime: a.mime, size: a.size, sent: a.size, attachment: a });
      if (a.kind === 'image') {
        // The saved text already includes any references the person kept.
        x.marker = marker(++images, imageFormat(x));
        void wk.picture(a).then((u) => ((x.cached = true), (x.thumb = u)), () => {});
      }
      return x;
    });
    wk.drafts.set(boxKey(key), list);
  });
  // Kept on every change: the words as typed, each choice, each file once it has finished uploading.
  $effect(() => {
    const key = app.newKey;
    void JSON.stringify(app.newThread);
    const box = wk.drafts.get(boxKey(key));
    // Files still uploading or refused are not kept; the ones before them stay until the box says otherwise.
    const ready = box ? box.filter((d) => d.attachment).map((d) => d.attachment!) : undefined;
    syncDraft(app, ready);
  });
  return {
    /** It is a draft (words or files kept), so its bar says Draft. */
    get on() {
      return !!findDraft(app.newKey) && !isSending(app.newKey ?? '');
    },
  };
}

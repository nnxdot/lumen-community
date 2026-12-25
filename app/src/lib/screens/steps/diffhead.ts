// r12-activity (6): what a changed file's head inside a reply can do with the file (StepDiff.svelte). Where the file is
// in the thread's folder and the editors the computer the files are on offers come from the Files panel's first list
// (`files.list`, asked once a thread while the app runs); Viewed is the thread's review itself (state/review.svelte.ts),
// so marking it here marks it there and back.
import type { App } from '../../state/app.svelte';
import type { FileEditor } from '../../protocol/types';
import type { ReviewView } from '../../state/review.svelte';
import { openFiles } from '../files/open.svelte';

export interface FileTools {
  /** The file's path in the thread's folder, as the review and the Files panel name it. */
  rel: string;
  /** The editor it opens in, on this computer; none where the files are elsewhere or none is offered. */
  editor: FileEditor | null;
  /** The app's own Files panel can show it. */
  files: boolean;
  review: ReviewView | null;
  /** The file's text as it is now; null where it is gone, not text, or can't be read. */
  read(): Promise<string | null>;
  open(): void;
}

/** A step's path (often whole) and a review's (from the folder) name the same file. */
export const sameFile = (a: string, b: string) => !!a && !!b && (a === b || a.endsWith('/' + b) || b.endsWith('/' + a));

const places = new Map<string, Promise<{ root: string; editors: FileEditor[] }>>();
function place(app: App, id: string) {
  let p = places.get(id);
  if (!p) {
    p = app.engine.call('files.list', { threadId: id, dir: '' }).then(
      (r) => ({ root: r.root, editors: r.editors ?? [] }),
      () => ({ root: '', editors: [] }),
    );
    places.set(id, p);
  }
  return p;
}

export async function fileTools(app: App, id: string, path: string, reviewed: boolean): Promise<FileTools> {
  const files = app.has('files-panel');
  const at = files ? await place(app, id) : { root: '', editors: [] };
  const root = at.root.replace(/[\\/]+$/, '');
  const rel = root && (path.startsWith(root + '/') || path.startsWith(root + '\\')) ? path.slice(root.length + 1) : path;
  const s = app.shells.get(id);
  const here = !!app.machine(s?.machineId)?.self && !app.client;
  const editor = here ? (at.editors[0] ?? null) : null;
  const review = reviewed ? (await import('../../state/review.svelte')).reviewFor(app, id) : null;
  return {
    rel,
    editor,
    files,
    review,
    async read() {
      if (!files) return null;
      try {
        const r = await app.engine.call('files.read', { threadId: id, path: rel });
        return r.kind === 'text' && typeof r.text === 'string' ? r.text : null;
      } catch {
        return null;
      }
    },
    open() {
      if (editor) void app.engine.call('files.open', { threadId: id, path: rel, how: 'editor', editor: editor.id }).catch((e) => app.fail(e));
      else openFiles(app, id, rel);
    },
  };
}

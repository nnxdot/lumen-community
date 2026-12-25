import type { App } from '../state/app.svelte';
import { knownShell } from '../shell/index';

// A single listener on the scrolling list also covers rows recycled by the virtual list.
export function fileDrop(node: HTMLElement, app: App) {
  let marked: HTMLElement | undefined;
  function mark(row?: HTMLElement) {
    if (row === marked) return;
    marked?.classList.remove('drop-files');
    marked = row;
    row?.classList.add('drop-files');
  }
  function target(el: EventTarget | null) {
    const row = el instanceof Element ? el.closest<HTMLElement>('.irw[data-id]') : null;
    return row && node.contains(row) ? row : undefined;
  }
  async function receive(row: HTMLElement, files: File[] | string[]) {
    const id = row.dataset.id;
    mark();
    if (!id || !files.length || !app.has('attachments') || app.guest || !app.shells.has(id)) return;
    app.openThread(id);
    const { attach, attachPaths } = await import('../state/work.svelte');
    if (!app.shells.has(id)) return;
    if (typeof files[0] === 'string') attachPaths(app, id, files as string[]);
    else attach(app, id, files as File[]);
  }
  const stop = knownShell?.onListDrop?.((el, paths) => {
    const row = target(el);
    if (paths && row) void receive(row, paths);
    else mark(row);
    return !!row;
  });
  function drag(e: DragEvent) {
    if (!e.dataTransfer?.types.includes('Files')) return;
    const row = target(e.target);
    mark(row);
    if (!row) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.type === 'drop') {
      mark();
      if (!knownShell?.byPath) void receive(row, Array.from(e.dataTransfer.files));
    }
  }
  function leave(e: DragEvent) { if (!target(e.relatedTarget)) mark(); }
  node.addEventListener('dragover', drag);
  node.addEventListener('dragleave', leave);
  node.addEventListener('drop', drag);
  return { destroy() {
    stop?.();
    mark();
    node.removeEventListener('dragover', drag);
    node.removeEventListener('dragleave', leave);
    node.removeEventListener('drop', drag);
  } };
}

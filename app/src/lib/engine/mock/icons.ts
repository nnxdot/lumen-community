// ICONS.md in the MockEngine: the demo's two found icons and project.iconSet. Loaded when first asked for, so none of
// it is in the first script. The pictures are drawn here as SVG: the relay's mast and the site's globe (Lucide
// shapes) in white on each project's colour, as a repository's own icon file would be.
import type * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';

interface Inside {
  w: { projects: P.Project[] };
  emit(event: string, data: unknown): void;
}
const svg = (bg: string, inner: string) =>
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect width="24" height="24" fill="${bg}"/><g transform="translate(4.8 4.8) scale(.6)" fill="none" stroke="#fff" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">${inner}</g></svg>`;
const FOUND: Record<string, { svg: string; icon: P.ProjectIcon }> = {
  'p-relay': {
    icon: { v: 'r1', from: 'found', name: 'docs/icon.svg' },
    svg: svg('#b8701f', '<path d="M4.9 16.1C1 12.2 1 5.8 4.9 1.9"/><path d="M7.8 4.7a6.14 6.14 0 0 0-.8 7.5"/><circle cx="12" cy="9" r="2"/><path d="M16.2 4.8c2 2 2.26 5.11.8 7.47"/><path d="M19.1 1.9a9.96 9.96 0 0 1 0 14.1"/><path d="M9.5 18h5"/><path d="m8 22 4-11 4 11"/>'),
  },
  'p-site': {
    icon: { v: 's1', from: 'found', name: 'public/favicon.svg' },
    svg: svg('#3f6fc6', '<circle cx="12" cy="12" r="10"/><path d="M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20"/><path d="M2 12h20"/>'),
  },
};
/** A picked file stands in as a plain picture: a square of the project's colour with a white ring. */
const picked = new Map<string, string>();
const b64 = (s: string) => btoa(unescape(encodeURIComponent(s)));

export async function handle(m: Inside, method: string, p: Record<string, unknown>) {
  const pr = m.w.projects.find((x) => x.id === p.id);
  if (!pr) throw new EngineError('not-found', 'no such project');
  if (method === 'project.icon') {
    if (!pr.icon) throw new EngineError('not-found', 'the project has no icon');
    const s = picked.get(pr.id) ?? FOUND[pr.id]?.svg;
    if (!s) throw new EngineError('not-found', 'the project has no icon');
    return { mime: 'image/svg+xml', data: b64(s), v: pr.icon.v };
  }
  // project.iconSet
  const path = typeof p.path === 'string' ? p.path : undefined;
  if (path !== undefined) {
    const name = path.split(/[/\\]/).pop() ?? '';
    if (!/\.(png|ico|svg|jpe?g|webp)$/i.test(name)) throw new EngineError('bad-request', 'an icon is a PNG, ICO, SVG, JPEG or WebP file');
    picked.set(pr.id, svg(pr.color, '<circle cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="3"/>'));
    pr.icon = { v: 'p' + Date.now().toString(36), from: 'picked', name };
    delete pr.iconLetter;
  } else if (p.letter === true) {
    picked.delete(pr.id);
    delete pr.icon;
    pr.iconLetter = true;
  } else {
    picked.delete(pr.id);
    delete pr.iconLetter;
    if (FOUND[pr.id]) pr.icon = { ...FOUND[pr.id].icon };
    else delete pr.icon;
  }
  m.emit('project', { project: pr });
  return { project: pr };
}

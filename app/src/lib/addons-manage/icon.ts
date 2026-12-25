// Round 19, lane addons-manage: the icon an add-on's row and page draw. A manifest's icon is a Lumen icon name
// ("icon:calendar") or a file in its bundle; a file is the add-on's own, drawn by lane screens where it has the files,
// so here it is Lumen's add-on mark until then. A name that isn't a plain icon name is the mark too.
export const ADDON_MARK = 'layers';
export function iconOf(icon?: string): string {
  if (!icon?.startsWith('icon:')) return ADDON_MARK;
  const n = icon.slice(5);
  return /^[a-z0-9][a-z0-9-]{0,40}$/.test(n) ? n : ADDON_MARK;
}

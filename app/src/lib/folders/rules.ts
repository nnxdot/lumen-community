// Round 28 (lane folders, Sam's 105): her folders' rules, the same as the engine's (lumen-proto `thread_folders.rs`):
// what a folder may be, a thread in one folder at most, a folder's entry in her order of a place, and a theme's folder
// defaults. Pure: the tests, the MockEngine and the theme's check use them.
import type { ThemeFolders, ThreadFolder } from '../protocol/types-folders';

export const FOLDERS_MAX = 200;
export const FOLDER_ID_MAX = 40;
export const FOLDER_NAME_MAX = 60;
export const FOLDER_PICTURE_MAX = 48 * 1024;
export const FOLDER_PICTURES_MAX = 768 * 1024;
const THREADS_MAX = 2000;
const THREAD_ID_MAX = 200;
/** A folder's entry in her order of a place (`listOrders`). */
export const FOLDER_PREFIX = 'folder_';
export const folderEntry = (id: string) => FOLDER_PREFIX + id;
export const entryFolder = (x: string) => (x.startsWith(FOLDER_PREFIX) ? x.slice(FOLDER_PREFIX.length) : null);

export const folderIdOk = (id: string) => typeof id === 'string' && id.length > 0 && id.length <= FOLDER_ID_MAX && /^[a-z0-9_-]+$/.test(id);
/** A name trimmed, or null where it can't be one. */
export function folderName(n: unknown): string | null {
  const t = typeof n === 'string' ? n.trim() : '';
  return t && [...t].length <= FOLDER_NAME_MAX && !/\p{Cc}/u.test(t) ? t : null;
}
export const pictureOk = (p: unknown) => typeof p === 'string' && p.length <= FOLDER_PICTURE_MAX && /^data:image\/(png|jpeg|webp|gif);base64,[A-Za-z0-9+/=]+$/.test(p);

/** Her folders as the engine keeps them (each checked, a thread in its first folder only, "" icons and pictures left
 *  out), or the first problem in words. */
export function tidyFolders(v: unknown, iconOk: (n: string) => boolean = () => true): ThreadFolder[] | string {
  if (!Array.isArray(v)) return 'threadFolders: a list of folders';
  if (v.length > FOLDERS_MAX) return `threadFolders: at most ${FOLDERS_MAX} folders`;
  const out: ThreadFolder[] = [];
  const seen = new Set<string>();
  let pictures = 0;
  for (const f of v as Partial<ThreadFolder>[]) {
    const id = typeof f?.id === 'string' ? f.id.trim() : '';
    if (!folderIdOk(id)) return `threadFolders: a folder's id is 1 to ${FOLDER_ID_MAX} of a-z, 0-9, - and _ ("${id}")`;
    if (out.some((x) => x.id === id)) return `threadFolders: two folders have the id ${id}`;
    const name = folderName(f.name);
    if (!name) return `threadFolders: a folder's name is 1 to ${FOLDER_NAME_MAX} characters on one line (${id})`;
    const icon = typeof f.icon === 'string' && f.icon.trim() ? f.icon.trim() : undefined;
    if (icon && !iconOk(icon)) return `threadFolders: ${icon} is not an icon of Lumen's tables (${id})`;
    const picture = typeof f.picture === 'string' && f.picture ? f.picture : undefined;
    if (picture && !pictureOk(picture)) return `threadFolders: a picture is a PNG, JPEG, WebP or GIF as a data: address of at most 48 KB (${id})`;
    pictures += picture?.length ?? 0;
    const threads: string[] = [];
    for (const raw of Array.isArray(f.threads) ? f.threads : []) {
      const t = typeof raw === 'string' ? raw.trim() : '';
      if (!t || [...t].length > THREAD_ID_MAX || /\p{Cc}/u.test(t)) return `threadFolders: a thread id is 1 to ${THREAD_ID_MAX} characters on one line (${id})`;
      if (!seen.has(t)) {
        seen.add(t);
        threads.push(t);
      }
    }
    if (threads.length > THREADS_MAX) return `threadFolders: at most ${THREADS_MAX} threads in a folder (${id})`;
    out.push({ id, name, ...(icon ? { icon } : {}), ...(picture ? { picture } : {}), threads });
  }
  if (pictures > FOLDER_PICTURES_MAX) return 'threadFolders: the pictures together are at most 768 KB';
  return out;
}

/** Her order of a place with the entries of folders she no longer has taken out (as the engine does on every save). */
export function withoutGone(order: readonly string[] | undefined, folders: readonly ThreadFolder[]): string[] | undefined {
  if (!order) return order;
  return order.filter((x) => {
    const f = entryFolder(x);
    return f === null || folders.some((y) => y.id === f);
  });
}

/** A theme's `folders`, each problem naming its field (theme.rs `check`, thread_folders.rs `check_theme_folders`). */
export function themeFoldersProblems(f: ThemeFolders | undefined, iconOk: (n: string) => boolean): string[] {
  if (!f) return [];
  const out: string[] = [];
  if (f.icon !== undefined && !iconOk(f.icon)) out.push(`folders.icon "${f.icon}" is not an icon of Lumen's tables (folder, folder-open, star, bookmark…).`);
  if (f.picture !== undefined && !pictureOk(f.picture)) out.push('folders.picture must be a PNG, JPEG, WebP or GIF as a data: address of at most 48 KB.');
  if (f.name !== undefined && !folderName(f.name)) out.push(`folders.name must be 1 to ${FOLDER_NAME_MAX} characters on one line.`);
  return out;
}

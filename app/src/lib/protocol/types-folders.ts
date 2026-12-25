// Round 28 (lane folders, Sam's 105): her own folders of threads, across projects and agents, kept with the settings
// (`Settings.threadFolders`, lumen-proto `thread_folders.rs`), so they survive a restart and every device connected to
// the computer has them. `settings.set` with `threadFolders` replaces the whole list. A folder's place in the Inbox and
// in Threads is her order of that place (`listOrders`): the entry `folder_<id>`; without one it sits at the top. A
// thread is in one folder at most; a folder deleted never deletes a thread. An engine that keeps them says
// `thread-folders` in its features; with one that doesn't, they are kept on the device.
import type { Id } from './types';

export interface ThreadFolder {
  /** 1 to 40 of a-z 0-9 - _. */
  id: string;
  /** 1 to 60 characters on one line. */
  name: string;
  /** An icon of Lumen's tables; absent: the theme's, else the folder. */
  icon?: string;
  /** Her own picture, a small data:image address; it wins over the icon. */
  picture?: string;
  /** Its threads in her order. */
  threads: Id[];
}

/** A theme's defaults for folders (`Theme.folders`): the icon and picture a folder wears with none of its own, and the
 *  name a new folder starts with. */
export interface ThemeFolders {
  icon?: string;
  picture?: string;
  name?: string;
}

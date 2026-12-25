// Round 28 (lane folders, Sam's 105): the words of her thread folders.
import { n0 } from './words';

const s = (n: number, one: string, many: string) => `${n0(n)} ${n === 1 ? one : many}`;

export const WFD = {
  folder: 'Folder',
  folders: 'Folders',
  moveTo: 'Move to folder',
  moveToTitle: 'Move to',
  newFolder: 'New folder…',
  /** A new folder's name where the theme gives none. */
  newName: 'New folder',
  takeOut: 'Take out of folder',
  rename: 'Rename…',
  renameTitle: 'Rename folder',
  nameTitle: 'Name the folder',
  make: 'Make',
  changeIcon: 'Change icon…',
  iconTitle: 'Folder icon',
  themeIcon: "Theme's icon",
  usePicture: 'Use a picture…',
  removePicture: 'Remove picture',
  pictureTooBig: 'That picture is too big. Try a smaller one.',
  pictureUnread: 'That picture could not be read.',
  delete: 'Delete folder',
  deleted: (name: string, n: number) => `${name} deleted. Its ${s(n, 'thread is', 'threads are')} back in the list.`,
  undo: 'Undo',
  made: (name: string) => `Made ${name}.`,
  movedIn: (name: string) => `Moved to ${name}.`,
  movedOut: 'Back in the list.',
  threads: (n: number) => s(n, 'thread', 'threads'),
  open: (name: string) => `Open ${name}`,
  close: (name: string) => `Close ${name}`,
  unread: 'Something inside is unread',
  part: {
    run: (n: number) => `${n0(n)} ${n === 1 ? 'asks' : 'ask'} to run`,
    ask: (n: number) => `${n0(n)} ${n === 1 ? 'asks' : 'ask'} you`,
    need: (n: number) => `${n0(n)} ${n === 1 ? 'needs' : 'need'} you`,
    failed: (n: number) => `${n0(n)} failed`,
    working: (n: number) => `${n0(n)} working`,
    review: (n: number) => (n === 1 ? 'Ready for review' : `${n0(n)} ready for review`),
    replied: (n: number) => `${n0(n)} replied`,
    done: () => 'All done',
    idle: () => 'Nothing running',
    empty: () => 'No threads yet',
  },
} as const;

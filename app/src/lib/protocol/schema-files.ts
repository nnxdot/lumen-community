// The Files panel (PROTOCOL-2.md, round 9): the runtime checks of `files.list`, `files.read`, `files.write` and
// `files.open`. Not in the first script: the MockEngine does not check their params, and the engine does; they load
// with the tests that merge them over schema.ts.
import type * as P from './types';
import { arr, bool, id, int, lit, obj, opt, str, type Check } from './schema';

const FileEntry = obj({ name: str, kind: lit('file', 'folder', 'link'), size: opt(int), link: opt(bool) });
const FileEditor = obj({ id: str, name: str });
const empty = obj({});

export const FILES_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'files.list': { params: obj({ threadId: id, dir: str, from: opt(int) }), reply: obj({ entries: arr(FileEntry), total: int, root: str, editors: opt(arr(FileEditor)) }) },
  'files.read': { params: obj({ threadId: id, path: str }), reply: obj({ kind: lit('text', 'binary', 'big'), text: opt(str), size: int, version: str, path: str, editable: bool }) },
  'files.write': { params: obj({ threadId: id, path: str, text: str, version: opt(str) }), reply: obj({ version: str }) },
  'files.open': { params: obj({ threadId: id, path: str, how: lit('app', 'reveal', 'editor'), editor: opt(str) }), reply: empty },
  'paths.check': { params: obj({ threadId: id, paths: arr(str) }), reply: obj({ paths: arr(obj({ path: str, kind: lit('file', 'folder', 'program', 'none'), rel: opt(str), text: opt(bool) })) }) },
  'paths.open': { params: obj({ threadId: id, path: str, how: lit('reveal', 'app', 'run') }), reply: empty },
};

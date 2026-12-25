// Round 26 (Sam's 17): a program's path split so its end stays when the row is short. The head (the folders) gives
// way with an ellipsis; the tail (the last folder and the program's name) is always whole.

export function splitPath(path: string): { head: string; tail: string } {
  if (!path) return { head: '', tail: '' };
  const sep = path.includes('\\') && !path.includes('/') ? '\\' : '/';
  const cut = path.lastIndexOf(sep);
  if (cut <= 0) return { head: '', tail: path };
  const before = path.lastIndexOf(sep, cut - 1);
  if (before <= 0) return { head: '', tail: path };
  return { head: path.slice(0, before), tail: path.slice(before) };
}

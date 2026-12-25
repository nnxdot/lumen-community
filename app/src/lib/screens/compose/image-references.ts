import type { Attachment } from '../../protocol/types';
import type { Draft } from '../../state/work.svelte';

export function imageFormat(d: Draft) {
  if (d.error || (d.attachment && d.attachment.kind !== 'image')) return '';
  const mime = (d.attachment?.mime ?? d.mime).match(/^image\/(png|jpe?g|gif|webp|bmp|avif|heic|svg\+xml)$/i)?.[1];
  const ext = d.name.match(/\.(png|jpe?g|gif|webp|bmp|avif|heic|svg)$/i)?.[1];
  return (mime ?? ext ?? (d.attachment?.kind === 'image' ? 'image' : '')).toLowerCase().replace('jpeg', 'jpg').replace('svg+xml', 'svg');
}

export function marker(n: number, format: string) {
  return `(image ${n} ${format})`;
}

// The number follows the order of the attached pictures, even with files between
// them or uploads completing out of order. Rewrite only the markers we inserted.
export function syncImages(drafts: Draft[], value: string, caret: number, removed?: Draft) {
  const renames = new Map<string, string>();
  const add: string[] = [];
  if (removed?.marker) renames.set(removed.marker, '');
  let number = 0;
  for (const d of drafts) {
    if (d === removed) continue;
    const format = imageFormat(d);
    const next = format ? marker(++number, format) : '';
    if (d.marker === next) continue;
    if (d.marker) renames.set(d.marker, next);
    else if (next) add.push(next);
    d.marker = next;
  }
  let pos = caret;
  const text = value.replace(/\(image \d+ [a-z0-9]+\)/g, (old, at: number) => {
    const replacement = renames.get(old);
    if (replacement === undefined) return old;
    if (at < caret) pos += replacement.length - Math.min(caret - at, old.length);
    return replacement;
  });
  if (!add.length) return { text, pos };
  const before = text.slice(0, pos), after = text.slice(pos);
  const insert = (/\S$/.test(before) ? ' ' : '') + add.join(' ') + (/^\s/.test(after) ? '' : ' ');
  return { text: before + insert + after, pos: pos + insert.length };
}

// Display only markers backed by a real attachment. Keep the original wire text for edits and copy.
export function messagePictures(text: string, files: Attachment[]) {
  const images = files.filter(f => f.kind === 'image');
  const used = new Set<string>();
  const parts: { words: string; picture?: Attachment }[] = [];
  let at = 0;
  if (images.length) for (const match of text.matchAll(/\(image ([1-9]\d*) ([a-z0-9]+)\)/g)) {
    const picture = images[Number(match[1]) - 1];
    if (!picture) continue;
    parts.push({ words: text.slice(at, match.index), picture });
    used.add(picture.id);
    at = match.index + match[0].length;
  }
  parts.push({ words: text.slice(at) });
  return { parts, rest: files.filter(f => !used.has(f.id)) };
}

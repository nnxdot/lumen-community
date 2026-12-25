// The reply points at the original, never a thumbnail's blob URL or an automatically
// re-uploaded copy. Attachment IDs come from the engine, not from the prompt.
export const mediaSelector = '[data-attachment], [data-reply-image], [data-reply-file], a[data-path]';

export function imageSource(src: string, label: string) {
  const path = src.trim();
  if (/^data:|^blob:/i.test(path)) return label && !/^(data|blob):/i.test(label.trim()) ? label : 'Embedded image';
  if (/^https?:\/\//i.test(path)) {
    try {
      const url = new URL(path);
      return url.origin + url.pathname;
    } catch { return label || 'Web image'; }
  }
  return path || label;
}

export function mediaExcerpt(el: HTMLElement) {
  const { attachment, name, replyImage, replyFile, path, line, col } = el.dataset;
  if (attachment && name) return (el.matches('.atf') ? 'File: ' : 'Image: ') + name + ' [attachment ' + attachment + ']';
  if (replyImage) return 'Image: ' + replyImage;
  if (replyFile) return 'File: ' + imageSource(replyFile, 'Embedded file');
  if (path) return 'File: ' + path + (line ? ':' + line + (col ? ':' + col : '') : '');
}

export function quotedPart(row: HTMLElement, excerpt: string) {
  // Match the actual attachment first. A filename can also occur in the surrounding text.
  for (const el of row.querySelectorAll<HTMLElement>(mediaSelector)) {
    if (mediaExcerpt(el) === excerpt) return el;
  }
  return Array.from(row.querySelectorAll<HTMLElement>('pre, .md p, .md li, .md blockquote, .md h1, .md h2, .md h3, .bub'))
    .find(el => el.textContent?.trim() === excerpt);
}

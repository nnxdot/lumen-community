// Browser tool bookkeeping belongs to the host. Keep literal examples in prose and code.
// Apply after cutting the reply at its original UTF-16 step offsets.
const prefix = '::browser-complete{title="';
const completed = /^::browser-complete\{title="(?:[^"\\]|\\.)*"\}[ \t]*\r?$/;

export function replyText(text: string, streaming = false): string {
  if (!text.includes(streaming ? '::' : '::browser-complete{')) return text;
  const lines = text.split('\n');
  let fence = '';
  return lines.filter((line, i) => {
    const mark = /^ {0,3}(`{3,}|~{3,})(.*)$/.exec(line);
    if (mark) {
      if (!fence) fence = mark[1];
      else if (mark[1].startsWith(fence) && !mark[2].trim()) fence = '';
    }
    if (fence) return true;
    const s = line.replace(/^ {0,3}/, '');
    if (completed.test(s)) return false;
    if (streaming && i === lines.length - 1 && s.startsWith('::') &&
        (prefix.startsWith(s) || (s.startsWith(prefix) && !s.includes('"}')))) return false;
    return true;
  }).join('\n');
}

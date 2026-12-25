// A readable Markdown quotation travels through the existing draft, queue, steer and
// offline transports. Keep it after the actual message so previews start with the user's words.
export interface InlineReply { id: string; author: string; excerpt: string }

export function quoteOf(id: string, author: string, words: string): InlineReply | undefined {
  const clean = words.trim().replace(/\r\n?/g, '\n');
  if (!clean || !/^[\w.:~-]{1,240}$/.test(id)) return;
  const excerpt = clean.length > 4000 ? clean.slice(0, 3999).replace(/[\uD800-\uDBFF]$/, '') + '…' : clean;
  return { id, author: author.replace(/[\r\n]/g, ' ').trim().slice(0, 120) || 'Agent', excerpt };
}

export function withReply(text: string, reply?: InlineReply) {
  if (!reply) return text;
  const body = reply.excerpt.replaceAll('\n', '\n> ');
  return text + '\n\n> In reply to ' + reply.author + ' [entry ' + reply.id + ']\n> ' + body;
}

export function splitReply(text: string): { text: string; reply?: InlineReply } {
  const at = text.lastIndexOf('\n\n> In reply to ');
  if (at < 0 || text.length - at > 13000) return { text };
  const lines = text.slice(at + 2).split('\n');
  const head = /^> In reply to (.{1,120}) \[entry ([\w.:~-]{1,240})\]$/.exec(lines.shift()!);
  if (!head || !lines.length || lines.some(l => !l.startsWith('> '))) return { text };
  const excerpt = lines.map(l => l.slice(2)).join('\n');
  if (!excerpt.trim() || excerpt.length > 4000) return { text };
  return { text: text.slice(0, at), reply: { id: head[2], author: head[1], excerpt } };
}

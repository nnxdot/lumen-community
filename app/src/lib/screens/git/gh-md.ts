// Round 17 (github): GitHub-flavoured Markdown as GitHub's pages hold it (a README, a pull request's or an issue's
// words, a comment), put into the shape the reply reader reads (markdown/parse.ts), before it is read. Nothing here
// becomes markup: HTML tags are read for what they mean (a picture, a link, a heading, a line break, code, bold) and
// every other tag is dropped, its words kept. A link or a picture inside the repository is made whole against it; a
// picture is drawn through the engine from GitHub's own hosts only (GhImg.svelte), never from anywhere else.
import { ghPicture } from './gh-img';

const FENCE = /^ {0,3}(```|~~~)/;
const attr = (tag: string, name: string) => {
  const m = new RegExp(`\\s${name}\\s*=\\s*(?:"([^"]*)"|'([^']*)'|([^\\s>]+))`, 'i').exec(tag);
  return m ? (m[1] ?? m[2] ?? m[3] ?? '').trim() : '';
};
const plain = (s: string) => s.replace(/[[\]()]/g, (c) => `\\${c}`);

/** An address in a repository's words made whole: a heading in the page, a file, a picture (raw). */
export function resolve(href: string, repo: string, branch: string, pic: boolean): string {
  const h = href.trim().replace(/^<|>$/g, '');
  if (/^[a-z][a-z0-9+.-]*:/i.test(h) || h.startsWith('//')) return h;
  if (h.startsWith('#')) return `https://github.com/${repo}${h}`;
  const path = h.replace(/^\.?\//, '').replace(/^(\.\.\/)+/, '');
  return pic ? `https://raw.githubusercontent.com/${repo}/${branch}/${path}` : `https://github.com/${repo}/blob/${branch}/${path}`;
}

/** One stretch of words outside code: its HTML read, its links and pictures made whole, its headings set apart. */
function prose(t: string, repo: string, branch: string): string {
  let s = t.replace(/<!--[\s\S]*?-->/g, '');
  s = s.replace(/<img\b[^>]*>/gi, (tag) => {
    const src = attr(tag, 'src');
    return src ? `![${plain(attr(tag, 'alt'))}](${resolve(src, repo, branch, true)})` : '';
  });
  s = s.replace(/<a\b([^>]*)>([\s\S]*?)<\/a>/gi, (_, a: string, inner: string) => {
    const href = attr(` ${a}`, 'href');
    return href ? `[${inner.trim()}](${resolve(href, repo, branch, false)})` : inner;
  });
  s = s.replace(/<h([1-6])\b[^>]*>([\s\S]*?)<\/h\1>/gi, (_, n: string, inner: string) => `\n\n${'#'.repeat(Number(n))} ${inner.replace(/\s+/g, ' ').trim()}\n\n`);
  s = s.replace(/<br\s*\/?>/gi, '  \n');
  s = s.replace(/<code>([\s\S]*?)<\/code>/gi, (_, c: string) => `\`${c}\``);
  s = s.replace(/<(b|strong)>([\s\S]*?)<\/\1>/gi, (_, _t, c: string) => `**${c}**`);
  s = s.replace(/<(i|em)>([\s\S]*?)<\/\1>/gi, (_, _t, c: string) => `*${c}*`);
  s = s.replace(/<summary\b[^>]*>([\s\S]*?)<\/summary>/gi, (_, c: string) => `\n\n**${c.trim()}**\n\n`);
  s = s.replace(/<\/?(p|div|details|picture|source|table|thead|tbody|tr|td|th|ul|ol|li|center|sup|sub|span|kbd|hr|dl|dt|dd)\b[^>]*>/gi, (m) => (/^<\/?(p|div|details|table|tr|ul|ol|hr)\b/i.test(m) ? '\n\n' : ''));
  s = s.replace(/<\/?[a-z][a-z0-9-]*\b[^>]*>/gi, '');
  // A picture that links somewhere: GitHub's own picture is drawn (the link is its own address's); a badge from
  // anywhere else is its words as the link.
  s = s.replace(/\[!\[([^\]\n]*)\]\(\s*<?([^)\s>]+)>?(?:\s+"[^"\n]*")?\s*\)\]\(\s*<?([^)\s>]+)>?\s*\)/g, (_, alt: string, img: string, href: string) => {
    const src = resolve(img, repo, branch, true);
    return ghPicture(src) ? `![${alt}](${src})` : `[${alt || href}](${resolve(href, repo, branch, false)})`;
  });
  s = s.replace(/(!?)\[([^\]\n]*)\]\(\s*<?([^)\s>]+)>?((?:\s+"[^"\n]*")?)\s*\)/g, (m, bang: string, words: string, href: string, title: string) =>
    /^https?:\/\//i.test(href) ? m : `${bang}[${words}](${resolve(href, repo, branch, !!bang)}${title})`,
  );
  // Each line: a heading underlined (setext) made a #-heading; a heading and a list set apart from the words beside.
  const ls = s.split('\n');
  const out: string[] = [];
  for (let i = 0; i < ls.length; i++) {
    const l = ls[i];
    const next = ls[i + 1] ?? '';
    const prev = out[out.length - 1] ?? '';
    if (l.trim() && !/^\s*([-*+]|\d+[.)])\s/.test(l) && !/^ {0,3}#/.test(l) && /^ {0,3}(=+|-{2,})\s*$/.test(next) && !/^\s*$/.test(l)) {
      out.push('', `${next.trim().startsWith('=') ? '#' : '##'} ${l.trim()}`, '');
      i++;
      continue;
    }
    if (/^ {0,3}#{1,6}\s/.test(l)) {
      out.push('', l, '');
      continue;
    }
    if (/^ {0,3}([-*+]|\d{1,9}[.)])\s/.test(l) && prev.trim() && !/^\s*([-*+]|\d{1,9}[.)])\s/.test(prev) && !/^\s{2,}/.test(l) && !/^\s*\|/.test(prev)) out.push('');
    out.push(l);
  }
  return out.join('\n');
}

/** A GitHub page's Markdown, ready for the reply reader. `branch`: the repository's default (pictures and files). */
export function ghDoc(text: string, repo: string, branch = 'HEAD'): string {
  const lines = text.replace(/\r\n?/g, '\n').split('\n');
  const parts: string[] = [];
  let buf: string[] = [];
  let fence: string | null = null;
  const flush = () => {
    if (buf.length) parts.push(fence === null ? prose(buf.join('\n'), repo, branch) : buf.join('\n'));
    buf = [];
  };
  for (const l of lines) {
    const f = FENCE.exec(l);
    if (fence === null && f) {
      flush();
      fence = f[1];
      buf.push(l);
    } else if (fence !== null && f && l.trim().startsWith(fence) && !l.trim().slice(3).trim()) {
      buf.push(l);
      flush();
      fence = null;
    } else buf.push(l);
  }
  flush();
  return parts.join('\n').replace(/\n{3,}/g, '\n\n');
}

/** The id GitHub gives a heading: its words, lower case, spaces as dashes, other marks gone. */
export const slug = (t: string) =>
  t.trim().toLowerCase().replace(/[^\p{L}\p{N}\s_-]/gu, '').replace(/\s/g, '-');

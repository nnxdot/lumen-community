// Round 17: the reply reader's tree written back as the HTML CommonMark's spec writes, only so tests can compare the
// two (the app never builds HTML from a reply: Markdown.svelte draws the tree as elements). Where Lumen draws on purpose
// what the spec doesn't (math, a GitHub short form, a path an agent named in its words), the words are written as is.
import type { Block, Inline, Item } from '../src/lib/markdown/parse';

export const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
const url = (s: string) => esc(encodeURI(s).replace(/%25([0-9a-fA-F]{2})/g, '%$1'));
const title = (t?: string) => (t ? ` title="${esc(t)}"` : '');

export function inl(xs: readonly Inline[]): string {
  return xs
    .map((x) => {
      switch (x.t) {
        case 'text': return esc(x.v);
        case 'code': return `<code>${esc(x.v)}</code>`;
        case 'strong': return `<strong>${inl(x.c)}</strong>`;
        case 'em': return `<em>${inl(x.c)}</em>`;
        case 'del': return `<del>${inl(x.c)}</del>`;
        case 'link': return x.num ? inl(x.c) : `<a href="${url(x.href)}"${title(x.title)}>${inl(x.c)}</a>`;
        case 'path': return x.href !== undefined ? `<a href="${url(x.href)}"${title(x.title)}>${x.w ? inl(x.w) : esc(x.v)}</a>` : x.code ? `<code>${esc(x.v)}</code>` : esc(x.v);
        case 'tip': return `<a href="${url(x.tip)}"${title(x.title)}>${inl(x.c)}</a>`;
        case 'img': return `<img src="${url(x.src)}" alt="${esc(x.alt)}"${title(x.title)} />`;
        case 'br': return '<br />\n';
        case 'math': return esc(x.display ? `$$${x.v}$$` : `$${x.v}$`);
        case 'kbd': case 'sub': case 'sup': return `<${x.t}>${inl(x.c)}</${x.t}>`;
      }
      return '';
    })
    .join('');
}
function items(its: Item[], loose: boolean): string {
  return its
    .map((it) => {
      const box = it.check === undefined ? '' : `<input${it.check ? ' checked=""' : ''} disabled="" type="checkbox"> `;
      const words = it.c.length || box ? (loose ? `<p>${box}${inl(it.c)}</p>` : box + inl(it.c)) : '';
      return `<li>${words}${it.more ? '\n' + html(it.more, !loose) : ''}${it.sub ? '\n' + list(it.sub.ordered, it.sub.start, it.sub.items, !!it.sub.loose) : ''}</li>`;
    })
    .join('\n');
}
const list = (ordered: boolean, start: number, its: Item[], loose: boolean) =>
  ordered ? `<ol${start !== 1 ? ` start="${start}"` : ''}>\n${items(its, loose)}\n</ol>` : `<ul>\n${items(its, loose)}\n</ul>`;
const ALIGN = { l: 'left', c: 'center', r: 'right' } as Record<string, string>;
/** `tight`: paragraphs of a tight list's item, written without their <p>. */
export function html(bs: Block[], tight = false): string {
  return bs
    .map((b) => {
      switch (b.t) {
        case 'p': return tight ? inl(b.c) : `<p>${inl(b.c)}</p>`;
        case 'h': return `<h${b.level}>${inl(b.c)}</h${b.level}>`;
        case 'hr': return '<hr />';
        case 'code': return `<pre><code${b.lang ? ` class="language-${esc(b.lang.split(/\s/)[0])}"` : ''}>${esc(b.v)}${b.v ? '\n' : ''}</code></pre>`;
        case 'quote': return `<blockquote>\n${b.blocks ? html(b.blocks) : b.c.length ? `<p>${inl(b.c)}</p>` : ''}\n</blockquote>`;
        case 'ul': case 'ol': return list(b.t === 'ol', b.start, b.items, !!b.loose);
        case 'pics': return `<p>${b.items.map((x) => `<img src="${url(x.src)}" alt="${esc(x.alt)}"${title(x.title)} />`).join('')}</p>`;
        case 'math': return `<p>$$${esc(b.v)}$$</p>`;
        case 'html': return `<p>${esc(b.v)}</p>`;
        case 'details': return `<details${b.open ? ' open' : ''}>${b.sum ? `<summary>${inl(b.sum)}</summary>` : ''}${html(b.blocks)}</details>`;
        case 'table': {
          const cell = (tag: string, c: Inline[], k: number) => `<${tag}${b.align[k] ? ` align="${ALIGN[b.align[k]]}"` : ''}>${inl(c)}</${tag}>`;
          const body = b.rows.length ? `\n<tbody>\n${b.rows.map((r) => `<tr>\n${r.map((c, k) => cell('td', c, k)).join('\n')}\n</tr>`).join('\n')}\n</tbody>` : '';
          return `<table>\n<thead>\n<tr>\n${b.head.map((c, k) => cell('th', c, k)).join('\n')}\n</tr>\n</thead>${body}\n</table>`;
        }
        case 'fn': return b.notes.map((n) => (n.blocks ? html(n.blocks) : `<p>${inl(n.c)}</p>`)).join('\n');
      }
      return '';
    })
    .filter(Boolean)
    .join('\n');
}
export const norm = (s: string) => s.replace(/\s+/g, ' ').replace(/> </g, '><').trim();

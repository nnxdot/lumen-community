// Only copy supported colour literals. Never load includes, extensions or token files.
export type CodePalette = {
  name: string;
  editor: Record<string, string>;
  terminal: Record<string, string>;
};
const colour = (v: unknown): v is string => typeof v === 'string' && /^#(?:[\da-f]{3,4}|[\da-f]{6}|[\da-f]{8})$/i.test(v);
const bad = 'Choose a VS Code colour theme JSON or JSONC file with embedded colours.';
export const MAX_THEME = 2_000_000;

function jsonc(text: string) {
  // Preserve quoted URLs, escaped quotes and literal commas in strings.
  const clean = text.replace(/^\uFEFF/, '').replace(/"(?:[^"\\]|\\.)*"|\/\/[^\n\r]*|\/\*[\s\S]*?\*\//g,
    part => part[0] === '"' ? part : ' ');
  return JSON.parse(clean.replace(/"(?:[^"\\]|\\.)*"|,\s*(?=[}\]])/g, part => part[0] === ',' ? '' : part));
}
const ansi = ['Black', 'Red', 'Green', 'Yellow', 'Blue', 'Magenta', 'Cyan', 'White'];
const syntax: Record<string, string> = {
  keyword: 'kw', storage: 'kw', string: 'str', 'constant.numeric': 'num', number: 'num',
  'entity.name.function': 'call', 'support.function': 'call', function: 'call', method: 'call',
  'entity.name.type': 'type', 'support.type': 'type', class: 'type', type: 'type', comment: 'com',
};
export function importCodePalette(text: string, filename: string): CodePalette {
  if (text.length > MAX_THEME) throw Error('Choose a theme under 2 MB.');
  let data;
  try { data = jsonc(text); } catch { throw Error(bad); }
  if (!data || typeof data !== 'object') throw Error(bad);
  const colors = data.colors ?? {};
  const editor: Record<string, string> = {};
  const terminal: Record<string, string> = {};
  for (const key of ['foreground', 'background', 'selectionBackground']) {
    const e = colors['editor.' + key];
    const t = colors['terminal.' + key];
    if (colour(e)) editor[key] = e;
    if (colour(t)) terminal[key] = t;
    else if (colour(e)) terminal[key] = e;
  }
  if (colour(colors['terminalCursor.foreground'])) terminal.cursor = colors['terminalCursor.foreground'];
  for (const prefix of ['', 'Bright']) for (const base of ansi) {
    const k = prefix + base;
    const v = colors['terminal.ansi' + k];
    if (colour(v)) terminal[k[0].toLowerCase() + k.slice(1)] = v;
  }
  function token(scope: unknown, value: unknown) {
    if (typeof scope !== 'string' || !colour(value)) return;
    for (const s of scope.split(',')) {
      const name = s.trim().split(/\s+/).pop() ?? '';
      for (const [key, k] of Object.entries(syntax)) if (name === key || name.startsWith(key + '.')) editor[k] = value;
    }
  }
  if (Array.isArray(data.tokenColors)) for (const entry of data.tokenColors) {
    for (const s of Array.isArray(entry?.scope) ? entry.scope : [entry?.scope]) token(s, entry?.settings?.foreground);
  }
  for (const [s, v] of Object.entries(data.semanticTokenColors ?? {})) {
    token(s, typeof v === 'object' && v ? (v as {foreground?: unknown}).foreground : v);
  }
  if (!Object.keys(editor).length && !Object.keys(terminal).length) throw Error(bad);
  const name = typeof data.name === 'string' && data.name.trim() ? data.name : filename.replace(/\.jsonc?$/i, '');
  return { name: name.slice(0, 80), editor, terminal };
}

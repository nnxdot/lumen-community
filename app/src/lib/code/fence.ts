// Markdown info strings are labels only. Never open paths or change the copied source.
const names = new Map(Object.entries({
  ts: 'TypeScript', typescript: 'TypeScript', tsx: 'TSX', js: 'JavaScript', javascript: 'JavaScript', jsx: 'JSX',
  rs: 'Rust', rust: 'Rust', py: 'Python', python: 'Python', kt: 'Kotlin', kotlin: 'Kotlin', swift: 'Swift',
  svelte: 'Svelte', vue: 'Vue', go: 'Go', java: 'Java', c: 'C', cs: 'C#', csharp: 'C#', cpp: 'C++',
  rb: 'Ruby', ruby: 'Ruby', php: 'PHP', sh: 'Shell', shell: 'Shell', bash: 'Bash', zsh: 'Zsh', ps1: 'PowerShell',
  json: 'JSON', yaml: 'YAML', yml: 'YAML', toml: 'TOML', css: 'CSS', html: 'HTML', xml: 'XML', sql: 'SQL',
  md: 'Markdown', txt: 'Text', text: 'Text', diff: 'Diff', Dockerfile: 'Shell', Makefile: 'Make'
}));
const pathLike = (v: string) => /[\\/]|\.[\w+-]+$|^(?:Dockerfile|Makefile)$/.test(v);

export function fenceInfo(info: string) {
  const raw = info.trim();
  const field = /(?:^|[\s{])(?:file(?:name)?|path|title)\s*[:=]\s*(?:"([^"]+)"|'([^']+)'|([^\s}]+))/i.exec(raw);
  const prefix = field ? raw.slice(0, field.index).trim() : raw;
  const first = prefix.split(/\s/, 1)[0];
  const pair = /^([\w+#-]+):(.+)$/.exec(first);
  const tagged = pair && pair[1].length > 1 && pathLike(pair[2]);
  let lang = tagged ? pair[1] : first;
  let file = (field?.[1] ?? field?.[2] ?? field?.[3] ?? (tagged ? pair[2] : '')).trim();
  if (!file && pathLike(first)) {
    file = prefix;
    lang = '';
  } else if (!file) {
    const rest = prefix.slice(first.length).trim().replace(/^(["'])(.*)\1$/, '$2');
    if (pathLike(rest) && !/[={}]/.test(rest)) file = rest;
  }
  const base = file.split(/[\\/]/).pop() ?? '';
  const ext = base.includes('.') ? base.slice(base.lastIndexOf('.') + 1) : '';
  const label = names.get((lang || ext).toLowerCase()) ?? (lang || names.get(base) || ext || 'Code');
  return { file, label, syntax: lang || file };
}

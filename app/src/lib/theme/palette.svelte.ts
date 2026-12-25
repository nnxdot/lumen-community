import { importCodePalette, type CodePalette } from './vscode';
const key = 'lumen.code.palette';
// Persist only the mapped colours, never the original file.
function read(): CodePalette | null {
  try {
    const p = JSON.parse(localStorage.getItem(key) ?? 'null') as CodePalette | null;
    if (!p || typeof p.name !== 'string' || !p.editor || !p.terminal) return null;
    if (Object.values({ ...p.terminal, ...p.editor }).some(v => !/^#[a-f0-9]{3,8}$/i.test(v))) return null;
    return p;
  } catch { return null; }
}
export const palette = $state<{ current: CodePalette | null }>({ current: read() });
export function chooseCodePalette(text?: string, filename = '') {
  const next = text === undefined ? null : importCodePalette(text, filename);
  try {
    if (next) localStorage.setItem(key, JSON.stringify(next));
    else localStorage.removeItem(key);
  } catch { /* current session only */ }
  palette.current = next;
}

// Round 19, lane addons-manage: a `.lumen-addon` file read in the app before anything is sent (ADDONS.md §2, §1.9):
// the file's own shape, and the caps, each problem listed. The engine checks all of it again (`addon.check`,
// `addon.install`); this only spares her a send that can't work, and says why in words.
import type { AddonInfo, PartInfo, Permissions } from './standin';
import { WAD } from './words';

export const CAPS = { bundle: 5 * 1024 * 1024, file: 2 * 1024 * 1024, files: 200, addons: 50 };
export interface AddonFile {
  format: 'lumen-addon-file/1';
  manifest: Record<string, unknown>;
  files: Record<string, string>;
}

/** The bytes a base64 string holds. */
export const b64size = (s: string) => Math.floor((s.replace(/=+$/, '').length * 3) / 4);

/** Reads the text of a file: the file, and what its install page shows, or every problem found. */
export function parseFile(text: string, have: number): { file: AddonFile; preview: AddonInfo } | { problems: string[] } {
  let j: unknown;
  try {
    j = JSON.parse(text);
  } catch {
    return { problems: [WAD.notAFile] };
  }
  const f = j as Partial<AddonFile>;
  if (!f || typeof f !== 'object' || f.format !== 'lumen-addon-file/1' || !f.manifest || typeof f.manifest !== 'object' || !f.files || typeof f.files !== 'object') return { problems: [WAD.notAFile] };
  const problems: string[] = [];
  const files = Object.entries(f.files);
  let total = 0;
  for (const [path, b] of files) {
    const s = typeof b === 'string' ? b64size(b) : 0;
    total += s;
    if (s > CAPS.file) problems.push(WAD.capFile(path));
  }
  if (files.length > CAPS.files) problems.push(WAD.capFiles(files.length));
  if (total > CAPS.bundle) problems.push(WAD.capBundle);
  if (have >= CAPS.addons) problems.push(WAD.capCount);
  if (problems.length) return { problems };
  const m = f.manifest as Record<string, unknown>;
  const parts = (Array.isArray(m.parts) ? m.parts : []) as Record<string, unknown>[];
  const preview: AddonInfo = {
    id: String(m.id ?? ''),
    name: String(m.name ?? m.id ?? ''),
    version: String(m.version ?? ''),
    description: typeof m.description === 'string' ? m.description : undefined,
    author: typeof m.author === 'string' ? m.author : undefined,
    licence: typeof m.licence === 'string' ? m.licence : undefined,
    credits: Array.isArray(m.credits) ? (m.credits as AddonInfo['credits']) : [],
    icon: typeof m.icon === 'string' ? m.icon : undefined,
    origin: 'imported',
    hash: '',
    logic: typeof m.logic === 'string',
    parts: parts.map((p) => ({ kind: p.kind, id: String(p.id ?? ''), on: Array.isArray(p.on) && p.on.length ? p.on : ['all'], title: p.title as string | undefined, name: p.name as string | undefined, active: false }) as PartInfo),
    // Core adds `logic` to what an add-on with logic.js asks (ADDONS.md §11).
    asked: { ...((m.permissions ?? {}) as Permissions), ...(typeof m.logic === 'string' ? { logic: true } : {}) },
    granted: {},
    enabled: true,
    devices: {},
    installedAt: 0,
    updatedAt: 0,
  };
  return { file: f as AddonFile, preview };
}

export async function readFile(f: File, have: number) {
  // A file far past the cap is refused before it is read at all.
  if (f.size > CAPS.bundle * 2) return { problems: [WAD.capBundle] };
  return parseFile(await f.text(), have);
}

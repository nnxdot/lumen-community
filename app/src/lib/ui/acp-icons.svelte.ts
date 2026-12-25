// A local display override. Only the downsampled PNG is saved, never a path or the original file.
const prefix = 'lumen.acp.icon.';
const revision = $state({ value: 0 });
const cache = new Map<string, string>();
if (typeof window !== 'undefined') window.addEventListener('storage', e => {
  if (e.key && !e.key.startsWith(prefix)) return;
  cache.clear();
  revision.value++;
});

export function acpIcon(id?: string) {
  if (!id?.startsWith('acp:')) return '';
  void revision.value;
  if (!cache.has(id)) {
    let src = '';
    try { src = localStorage.getItem(prefix + id) ?? ''; } catch { /* Storage unavailable */ }
    cache.set(id, src.startsWith('data:image/png;base64,') ? src : '');
  }
  return cache.get(id) ?? '';
}

export function setAcpIcon(id: string, url: string) {
  if (!id.startsWith('acp:')) return false;
  try {
    if (url) localStorage.setItem(prefix + id, url);
    else localStorage.removeItem(prefix + id);
    cache.set(id, url);
    revision.value++;
    return true;
  } catch { return false; }
}

export async function iconFromFile(file: File) {
  if (!['image/png','image/jpeg','image/webp'].includes(file.type) || file.size > 5 * 1024 * 1024) throw Error();
  const bitmap = await createImageBitmap(file);
  try {
    const canvas = document.createElement('canvas');
    canvas.width = canvas.height = 96;
    const ctx = canvas.getContext('2d');
    if (!ctx) throw Error();
    const scale = 96 / Math.max(bitmap.width, bitmap.height);
    const w = bitmap.width * scale, h = bitmap.height * scale;
    ctx.imageSmoothingQuality = 'high';
    ctx.drawImage(bitmap, (96-w)/2, (96-h)/2, w, h);
    return canvas.toDataURL('image/png');
  } finally { bitmap.close(); }
}

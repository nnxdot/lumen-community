// The person's own picture for the background: kept in this browser's IndexedDB only (never the engine, never another
// device), made smaller first (at most 1,600 px on its long side, as a JPEG), since only its brightness is used.
const DB = 'lumen-dots';
const STORE = 'pictures';
const KEY = 'own';
const LONG = 1600;

function db(): Promise<IDBDatabase> {
  return new Promise((res, rej) => {
    const q = indexedDB.open(DB, 1);
    q.onupgradeneeded = () => q.result.createObjectStore(STORE);
    q.onsuccess = () => res(q.result);
    q.onerror = () => rej(q.error);
  });
}
async function run<T>(mode: IDBTransactionMode, f: (s: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  const d = await db();
  try {
    return await new Promise<T>((res, rej) => {
      const q = f(d.transaction(STORE, mode).objectStore(STORE));
      q.onsuccess = () => res(q.result);
      q.onerror = () => rej(q.error);
    });
  } finally {
    d.close();
  }
}

/** The kept picture, or null. */
export async function loadOwn(): Promise<Blob | null> {
  try {
    const b = await run<Blob | undefined>('readonly', (s) => s.get(KEY) as IDBRequest<Blob | undefined>);
    return b instanceof Blob ? b : null;
  } catch {
    return null;
  }
}

/** A file the person picked: decoded (refused with an Error if it is not a picture), made smaller, kept. */
export async function keepOwn(file: Blob): Promise<Blob> {
  const url = URL.createObjectURL(file);
  try {
    const im = new Image();
    im.src = url;
    await im.decode();
    const sc = Math.min(1, LONG / Math.max(im.naturalWidth, im.naturalHeight));
    const c = document.createElement('canvas');
    c.width = Math.max(1, Math.round(im.naturalWidth * sc));
    c.height = Math.max(1, Math.round(im.naturalHeight * sc));
    c.getContext('2d')!.drawImage(im, 0, 0, c.width, c.height);
    const b = await new Promise<Blob>((res, rej) => c.toBlob((x) => (x ? res(x) : rej(new Error('encode'))), 'image/jpeg', 0.85));
    c.width = c.height = 0;
    await run('readwrite', (s) => s.put(b, KEY));
    return b;
  } finally {
    URL.revokeObjectURL(url);
  }
}

export async function forgetOwn() {
  try {
    await run('readwrite', (s) => s.delete(KEY));
  } catch {
    /* nothing kept */
  }
}

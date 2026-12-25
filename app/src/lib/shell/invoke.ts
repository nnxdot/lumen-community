// Tauri's invoke, loaded with its first call (lane fix2: the first script's cap): a browser never calls it, so a
// browser's first script carries none of Tauri's API, and in the app the module is local and loads at once.
export function invoke<T = unknown>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  return import('@tauri-apps/api/core').then((m) => m.invoke<T>(cmd, args));
}

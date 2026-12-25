// A file card occasionally arrives with its type omitted. Only infer it for
// an unambiguous local path and display metadata, never for a chart or URL.
export function fileVisualKind(o: Record<string, unknown>): 'html' | 'image' | 'model' | undefined {
  if (typeof o.path !== 'string' || o.path.length > 2000 || Object.keys(o).some(k => !['path', 'title', 'height', 'caption'].includes(k))) return;
  const path = o.path.trim();
  if (/^(?:[a-z][a-z0-9+.-]*:|[/\\]{2})/i.test(path) && !/^[a-z]:[/\\]/i.test(path)) return;
  if (/\.html?$/i.test(path)) return 'html';
  if (/\.(?:png|jpe?g|gif|webp|svg)$/i.test(path)) return 'image';
  if (/\.(?:glb|gltf|obj)$/i.test(path)) return 'model';
}

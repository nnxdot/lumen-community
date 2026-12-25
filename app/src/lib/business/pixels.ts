// Only the small preview is shared. No filename, embedded metadata, URL or
// original encoding. Fixed-size RGB565 also bounds decoding on every reader.
const side = 48;
export function pack(rgba: Uint8ClampedArray) {
  if (rgba.length !== side * side * 4) throw new Error('Unexpected dimensions');
  let bytes = '';
  for (let i = 0; i < rgba.length; i += 4) {
    const rgb = ((rgba[i] >> 3) << 11) | ((rgba[i + 1] >> 2) << 5) | (rgba[i + 2] >> 3);
    bytes += String.fromCharCode(rgb >> 8, rgb & 255);
  }
  return btoa(bytes).replaceAll('+','-').replaceAll('/','_');
}
export function unpack(text: string) {
  if (text.length !== 6144 || /[^A-Za-z0-9_-]/.test(text)) throw new Error('Invalid preview');
  const bytes = atob(text.replaceAll('-','+').replaceAll('_','/'));
  const rgba = new Uint8ClampedArray(side * side * 4);
  for (let i = 0; i < bytes.length; i += 2) {
    const rgb = (bytes.charCodeAt(i) << 8) | bytes.charCodeAt(i+1);
    rgba.set([(rgb >> 11) * 255 / 31, ((rgb >> 5) & 63) * 255 / 63, (rgb & 31) * 255 / 31, 255], i * 2);
  }
  return rgba;
}
export function preview(node: HTMLCanvasElement, text: string) {
  const draw = (value: string) => {
    node.width = node.height = side;
    node.getContext('2d')?.putImageData(new ImageData(unpack(value), side, side), 0, 0);
  };
  draw(text);
  return { update: draw };
}
export async function thumbnail(file: File) {
  if (!['image/png', 'image/jpeg', 'image/webp'].includes(file.type) || file.size > 5 * 1024 * 1024) {
    throw new Error('Choose a PNG, JPEG or WebP up to 5 MiB.');
  }
  const image = await createImageBitmap(file);
  try {
    const canvas = document.createElement('canvas');
    canvas.width = canvas.height = side;
    const ctx = canvas.getContext('2d')!;
    ctx.fillStyle = 'white';
    ctx.fillRect(0, 0, side, side);
    const scale = side / Math.max(image.width, image.height);
    const w = image.width * scale, h = image.height * scale;
    ctx.drawImage(image, (side-w)/2, (side-h)/2, w, h);
    return pack(ctx.getImageData(0, 0, side, side).data);
  } finally { image.close(); }
}

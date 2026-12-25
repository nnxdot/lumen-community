// Round 15, lane visuals (part 7): a glTF 2.0 model (`.glb`, or `.gltf` with its buffers inside as `data:` or in a
// file beside it), read by Lumen's own reader into parts Lumen draws (gl.ts): each mesh primitive of triangles placed
// by its node's matrix, coloured by its material's base colour. Textures, skins, morphs and animation are passed by
// (a part keeps its base colour); a model packed with Draco or meshopt says so. Only bytes are read here: nothing in
// a model runs, and a buffer is never fetched from the web.
import { MODEL_LIMITS, type Part } from './model';

export class Packed extends Error {}
class Bad extends Error {}

type J = Record<string, unknown>;
const obj = (v: unknown): J => (v && typeof v === 'object' && !Array.isArray(v) ? (v as J) : {});
const arr = (v: unknown): unknown[] => (Array.isArray(v) ? v : []);
const num = (v: unknown, d = 0) => (typeof v === 'number' && Number.isFinite(v) ? v : d);

/** A buffer a `.gltf` names by its `uri`, read beside the model; null when it can't be. */
export type Beside = (uri: string) => Promise<Uint8Array | null>;

export async function readGltf(bytes: Uint8Array, beside?: Beside): Promise<Part[]> {
  let json: J;
  let bin: Uint8Array | null = null;
  const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  if (bytes.length >= 12 && dv.getUint32(0, true) === 0x46546c67) {
    if (dv.getUint32(4, true) !== 2) throw new Bad();
    let at = 12;
    json = {};
    while (at + 8 <= bytes.length) {
      const len = dv.getUint32(at, true),
        type = dv.getUint32(at + 4, true);
      const body = bytes.subarray(at + 8, at + 8 + len);
      if (body.length < len) throw new Bad();
      if (type === 0x4e4f534a) json = JSON.parse(new TextDecoder().decode(body));
      else if (type === 0x004e4942) bin = body;
      at += 8 + len;
    }
  } else json = JSON.parse(new TextDecoder().decode(bytes));
  const req = arr(json.extensionsRequired).map(String);
  if (req.some((e) => /draco|meshopt|KHR_mesh_quantization/i.test(e))) throw new Packed();

  const buffers: (Uint8Array | null)[] = [];
  for (const b of arr(json.buffers)) {
    const uri = obj(b).uri;
    if (typeof uri !== 'string') buffers.push(bin);
    else if (uri.startsWith('data:')) buffers.push(dataUri(uri));
    else if (/^[a-z][\w+.-]*:/i.test(uri) || uri.startsWith('/') || uri.includes('..')) buffers.push(null);
    else buffers.push(beside ? await beside(decodeURIComponent(uri)) : null);
  }
  const views = arr(json.bufferViews).map(obj);
  const accessors = arr(json.accessors).map(obj);
  const SIZE: Record<string, number> = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4, MAT4: 16 };
  const BYTES: Record<number, number> = { 5120: 1, 5121: 1, 5122: 2, 5123: 2, 5125: 4, 5126: 4 };
  function read(k: number): { data: Float32Array | Uint32Array; size: number; count: number } {
    const a = accessors[k];
    if (!a) throw new Bad();
    const size = SIZE[String(a.type)] ?? 0;
    const ct = num(a.componentType);
    const count = num(a.count);
    if (!size || !BYTES[ct] || count < 0 || count > MODEL_LIMITS.vertices * 3) throw new Bad();
    const v = views[num(a.bufferView, -1)];
    const isFloat = ct === 5126;
    const out = isFloat ? new Float32Array(count * size) : new Uint32Array(count * size);
    if (!v) return { data: out, size, count };
    const buf = buffers[num(v.buffer, -1)];
    if (!buf) throw new Bad();
    const stride = num(v.byteStride) || size * BYTES[ct];
    const base = num(v.byteOffset) + num(a.byteOffset);
    const d = new DataView(buf.buffer, buf.byteOffset, buf.byteLength);
    const norm = a.normalized === true;
    for (let i = 0; i < count; i++)
      for (let c = 0; c < size; c++) {
        const o = base + i * stride + c * BYTES[ct];
        if (o + BYTES[ct] > buf.length) throw new Bad();
        let x: number;
        switch (ct) {
          case 5126: x = d.getFloat32(o, true); break;
          case 5125: x = d.getUint32(o, true); break;
          case 5123: x = d.getUint16(o, true); if (norm) x /= 65535; break;
          case 5121: x = d.getUint8(o); if (norm) x /= 255; break;
          case 5122: x = d.getInt16(o, true); if (norm) x = Math.max(x / 32767, -1); break;
          default: x = d.getInt8(o); if (norm) x = Math.max(x / 127, -1);
        }
        out[i * size + c] = x;
      }
    return { data: out, size, count };
  }
  const materials = arr(json.materials).map(obj);
  const colour = (k: unknown): [number, number, number, number] | undefined => {
    const m = materials[num(k, -1)];
    const f = arr(obj(m?.pbrMetallicRoughness).baseColorFactor).map((x) => num(x, 1));
    return f.length === 4 ? (f as [number, number, number, number]) : m ? [0.8, 0.8, 0.8, 1] : undefined;
  };
  const meshes = arr(json.meshes).map(obj);
  const nodes = arr(json.nodes).map(obj);
  const parts: Part[] = [];
  let faces = 0;
  const seen = new Set<number>();
  function visit(n: number, parent: Float64Array, depth: number) {
    if (depth > 64 || seen.size > 10000) return;
    const node = nodes[n];
    if (!node) return;
    seen.add(n);
    const m = mul(parent, local(node));
    const mesh = meshes[num(node.mesh, -1)];
    if (mesh) {
      for (const [pi, raw] of arr(mesh.primitives).entries()) {
        const p = obj(raw);
        if (num(p.mode, 4) !== 4) continue;
        const ext = obj(p.extensions);
        if (ext.KHR_draco_mesh_compression || ext.EXT_meshopt_compression) throw new Packed();
        const at = obj(p.attributes);
        if (at.POSITION === undefined) continue;
        const pos = read(num(at.POSITION, -1));
        if (pos.size !== 3) continue;
        const P = new Float32Array(pos.count * 3);
        for (let i = 0; i < pos.count; i++) {
          const x = pos.data[i * 3], y = pos.data[i * 3 + 1], z = pos.data[i * 3 + 2];
          P[i * 3] = m[0] * x + m[4] * y + m[8] * z + m[12];
          P[i * 3 + 1] = m[1] * x + m[5] * y + m[9] * z + m[13];
          P[i * 3 + 2] = m[2] * x + m[6] * y + m[10] * z + m[14];
        }
        const idx = p.indices !== undefined ? Uint32Array.from(read(num(p.indices, -1)).data) : Uint32Array.from({ length: pos.count - (pos.count % 3) }, (_, i) => i);
        for (const i of idx) if (i >= pos.count) throw new Bad();
        faces += idx.length / 3;
        if (faces > MODEL_LIMITS.faces) throw new Bad();
        const name = String(node.name ?? mesh.name ?? '') || `Part ${parts.length + 1}`;
        parts.push({ name: arr(mesh.primitives).length > 1 && pi > 0 ? `${name} ${pi + 1}` : name, colour: colour(p.material), pos: P, tris: idx });
      }
    }
    for (const c of arr(node.children)) if (!seen.has(num(c, -1))) visit(num(c, -1), m, depth + 1);
  }
  const scenes = arr(json.scenes).map(obj);
  const scene = scenes[num(json.scene, 0)];
  const roots = scene ? arr(scene.nodes).map((x) => num(x, -1)) : nodes.map((_, i) => i).filter((i) => !nodes.some((o) => arr(o.children).includes(i)));
  const I = new Float64Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
  for (const r of roots) visit(r, I, 0);
  if (!parts.length && !nodes.length) {
    // A file with meshes but no nodes: each mesh once, where it is.
    for (const [k] of meshes.entries()) {
      nodes.push({ mesh: k });
      visit(nodes.length - 1, I, 0);
    }
  }
  return parts;
}

function local(n: J): Float64Array {
  const mx = arr(n.matrix).map((x) => num(x));
  if (mx.length === 16) return Float64Array.from(mx);
  const t = arr(n.translation).map((x) => num(x));
  const r = arr(n.rotation).map((x) => num(x));
  const s = arr(n.scale).map((x) => num(x, 1));
  const [x, y, z, w] = r.length === 4 ? r : [0, 0, 0, 1];
  const [sx, sy, sz] = s.length === 3 ? s : [1, 1, 1];
  const [tx, ty, tz] = t.length === 3 ? t : [0, 0, 0];
  return new Float64Array([
    (1 - 2 * (y * y + z * z)) * sx, 2 * (x * y + z * w) * sx, 2 * (x * z - y * w) * sx, 0,
    2 * (x * y - z * w) * sy, (1 - 2 * (x * x + z * z)) * sy, 2 * (y * z + x * w) * sy, 0,
    2 * (x * z + y * w) * sz, 2 * (y * z - x * w) * sz, (1 - 2 * (x * x + y * y)) * sz, 0,
    tx, ty, tz, 1,
  ]);
}
function mul(a: Float64Array, b: Float64Array): Float64Array {
  const o = new Float64Array(16);
  for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) o[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3];
  return o;
}
function dataUri(uri: string): Uint8Array | null {
  const m = /^data:[^;,]*(;base64)?,(.*)$/s.exec(uri);
  if (!m) return null;
  try {
    if (!m[1]) return new TextEncoder().encode(decodeURIComponent(m[2]));
    const bin = atob(m[2]);
    const u = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) u[i] = bin.charCodeAt(i);
    return u;
  } catch {
    return null;
  }
}

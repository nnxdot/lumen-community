// A 3D model a reply points to (THREAD-17; the current Lumen's ModelFiles.kt reads the same three): OBJ, STL (binary
// and text) and PLY (text and little-endian binary), read here into triangles; glTF and the rest are not drawn (their
// own app opens them, where that is this computer). Then drawn by Model.svelte on a 2D canvas, flat shaded, farthest
// first, only when it is turned or zoomed: nothing runs while it is still.

export type Mesh = { pos: Float32Array; tris: Uint32Array; faces: number };
/** Round 15, lane visuals (part 7): `drawn` is what the 2D canvas draws when there is no WebGL; WebGL draws them all
 * (`faces`). */
export const MODEL_LIMITS = { vertices: 2_000_000, faces: 2_000_000, drawn: 60_000 };
export const DRAWN_KINDS = new Set(['obj', 'stl', 'ply', 'glb', 'gltf']);
/** Round 15: one part of a model, drawn in its own colour (linear 0 to 1, with alpha) and listed by its name. */
export type Part = { name: string; colour?: [number, number, number, number]; pos: Float32Array; tris: Uint32Array };

/** Round 15: a model as parts. An OBJ's groups and objects are its parts, coloured by its materials when `mtl` (the
 * text of the file its `mtllib` names) is given; STL and PLY are one part. glTF is read by gltf.ts. */
export function readParts(name: string, bytes: Uint8Array, mtl?: string | null): Part[] | null {
  const ext = name.split('.').pop()?.toLowerCase() ?? '';
  try {
    if (ext === 'obj') return objParts(new TextDecoder().decode(bytes), mtl ?? null);
    const m = readModel(name, bytes);
    if (!m) return null;
    // An STL is drawn standing (3D printing's Z up made the viewer's Y up).
    if (ext === 'stl') for (let i = 0; i < m.pos.length; i += 3) [m.pos[i + 1], m.pos[i + 2]] = [m.pos[i + 2], -m.pos[i + 1]];
    return [{ name: name.split(/[\\/]/).pop() ?? name, pos: m.pos, tris: m.tris }];
  } catch (e) {
    if (e instanceof Bad || e instanceof RangeError) return null;
    throw e;
  }
}
/** The file an OBJ's `mtllib` names, beside it. */
export const mtlOf = (text: string) => /^\s*mtllib\s+(.+?)\s*$/m.exec(text.slice(0, 200_000))?.[1] ?? null;

function mtlColours(text: string): Map<string, [number, number, number, number]> {
  const out = new Map<string, [number, number, number, number]>();
  let at: string | null = null;
  let alpha = 1;
  for (const raw of text.split('\n')) {
    const w = raw.trim().split(/\s+/);
    if (w[0] === 'newmtl') (at = w.slice(1).join(' ')), (alpha = 1), out.set(at, [0.8, 0.8, 0.8, 1]);
    else if (at && w[0] === 'Kd') {
      const [r, g, b] = w.slice(1, 4).map(Number);
      if ([r, g, b].every(Number.isFinite)) out.set(at, [r, g, b, alpha]);
    } else if (at && (w[0] === 'd' || w[0] === 'Tr')) {
      const v = Number(w[1]);
      if (Number.isFinite(v)) {
        alpha = w[0] === 'Tr' ? 1 - v : v;
        const c = out.get(at)!;
        c[3] = Math.max(0.15, Math.min(1, alpha));
      }
    }
  }
  return out;
}

function objParts(text: string, mtl: string | null): Part[] | null {
  const colours = mtl ? mtlColours(mtl) : new Map();
  const pos: number[] = [];
  type G = { name: string; mat?: string; tris: number[] };
  const groups: G[] = [];
  let g = null as G | null;
  let label = '';
  const open = (name: string, mat?: string) => {
    if (g && !g.tris.length) groups.pop();
    g = { name, mat, tris: [] };
    groups.push(g);
  };
  let faces = 0;
  for (const raw of text.split('\n')) {
    const l = raw.trim();
    if (l.startsWith('v ')) {
      const [x, y, z] = l.slice(2).trim().split(/\s+/).map(Number);
      if (![x, y, z].every(Number.isFinite)) throw new Bad();
      pos.push(x, y, z);
      if (pos.length / 3 > MODEL_LIMITS.vertices) throw new Bad();
    } else if (l.startsWith('o ') || l.startsWith('g ')) {
      label = l.slice(2).trim();
      open(label, (g as G | null)?.mat);
    } else if (l.startsWith('usemtl ')) {
      const mat = l.slice(7).trim();
      open(label || mat, mat);
    } else if (l.startsWith('f ')) {
      if (!g) open('');
      if (!g) continue;
      const n = pos.length / 3;
      const ix = l.slice(2).trim().split(/\s+/).map((t) => {
        const k = parseInt(t.split('/')[0], 10);
        return k < 0 ? n + k : k - 1;
      });
      for (let i = 1; i + 1 < ix.length; i++) (g as G).tris.push(ix[0], ix[i], ix[i + 1]);
      faces += Math.max(0, ix.length - 2);
      if (faces > MODEL_LIMITS.faces) throw new Bad();
    }
  }
  const n = pos.length / 3;
  const used = groups.filter((x) => x.tris.length);
  if (!used.length || n < 3) return null;
  for (const x of used) for (const t of x.tris) if (!(t >= 0 && t < n)) throw new Bad();
  const P = Float32Array.from(pos);
  // Parts of one name and colour are one part.
  const merged = new Map<string, G>();
  for (const x of used) {
    const k = `${x.name}\n${x.mat ?? ''}`;
    const m = merged.get(k);
    if (m) m.tris.push(...x.tris);
    else merged.set(k, { ...x, tris: [...x.tris] });
  }
  return [...merged.values()].slice(0, 200).map((x, i) => ({ name: x.name || x.mat || `Part ${i + 1}`, colour: x.mat ? colours.get(x.mat) : undefined, pos: P, tris: Uint32Array.from(x.tris) }));
}

class Bad extends Error {}

export function readModel(name: string, bytes: Uint8Array): Mesh | null {
  const ext = name.split('.').pop()?.toLowerCase() ?? '';
  try {
    if (ext === 'obj') return obj(new TextDecoder().decode(bytes));
    if (ext === 'stl') return stl(bytes);
    if (ext === 'ply') return ply(bytes);
  } catch (e) {
    if (e instanceof Bad || e instanceof RangeError) return null;
    throw e;
  }
  return null;
}

function mesh(pos: number[], tris: number[]): Mesh | null {
  if (!tris.length || pos.length < 9) return null;
  const n = pos.length / 3;
  for (const t of tris) if (t >= n) throw new Bad();
  return { pos: Float32Array.from(pos), tris: Uint32Array.from(tris), faces: tris.length / 3 };
}

function obj(text: string): Mesh | null {
  const pos: number[] = [];
  const tris: number[] = [];
  for (const raw of text.split('\n')) {
    const l = raw.trim();
    if (l.startsWith('v ')) {
      const [x, y, z] = l.slice(2).trim().split(/\s+/).map(Number);
      if (![x, y, z].every(Number.isFinite)) throw new Bad();
      pos.push(x, y, z);
      if (pos.length / 3 > MODEL_LIMITS.vertices) throw new Bad();
    } else if (l.startsWith('f ')) {
      const n = pos.length / 3;
      const ix = l.slice(2).trim().split(/\s+/).map((t) => {
        const k = parseInt(t.split('/')[0], 10);
        return k < 0 ? n + k : k - 1;
      });
      for (let i = 1; i + 1 < ix.length; i++) tris.push(ix[0], ix[i], ix[i + 1]);
      if (tris.length / 3 > MODEL_LIMITS.faces) throw new Bad();
    }
  }
  return mesh(pos, tris);
}

function stl(b: Uint8Array): Mesh | null {
  const dv = new DataView(b.buffer, b.byteOffset, b.byteLength);
  const count = b.length >= 84 ? dv.getUint32(80, true) : -1;
  if (count >= 0 && 84 + count * 50 === b.length) {
    if (count > MODEL_LIMITS.faces) throw new Bad();
    const pos = new Float32Array(count * 9);
    for (let f = 0; f < count; f++) for (let k = 0; k < 9; k++) pos[f * 9 + k] = dv.getFloat32(84 + f * 50 + 12 + k * 4, true);
    return { pos, tris: Uint32Array.from({ length: count * 3 }, (_, i) => i), faces: count };
  }
  const text = new TextDecoder().decode(b);
  if (!/^\s*solid/.test(text)) throw new Bad();
  const pos: number[] = [];
  for (const m of text.matchAll(/vertex\s+(\S+)\s+(\S+)\s+(\S+)/g)) {
    pos.push(+m[1], +m[2], +m[3]);
    if (pos.length / 3 > MODEL_LIMITS.vertices) throw new Bad();
  }
  if (pos.some((x) => !Number.isFinite(x))) throw new Bad();
  pos.length -= pos.length % 9;
  return mesh(pos, Array.from({ length: pos.length / 3 }, (_, i) => i));
}

const SIZES: Record<string, number> = { char: 1, uchar: 1, int8: 1, uint8: 1, short: 2, ushort: 2, int16: 2, uint16: 2, int: 4, uint: 4, int32: 4, uint32: 4, float: 4, float32: 4, double: 8, float64: 8 };
function ply(b: Uint8Array): Mesh | null {
  const headEnd = indexOf(b, 'end_header');
  if (headEnd < 0) throw new Bad();
  const head = new TextDecoder().decode(b.subarray(0, headEnd)).split(/\r?\n/);
  if (head[0].trim() !== 'ply') throw new Bad();
  const format = head.find((l) => l.startsWith('format'))?.split(/\s+/)[1];
  type El = { name: string; count: number; props: { name: string; type: string; list?: [string, string] }[] };
  const els: El[] = [];
  for (const l of head) {
    const w = l.trim().split(/\s+/);
    if (w[0] === 'element') els.push({ name: w[1], count: +w[2], props: [] });
    else if (w[0] === 'property' && els.length) els[els.length - 1].props.push(w[1] === 'list' ? { name: w[4], type: '', list: [w[2], w[3]] } : { name: w[2], type: w[1] });
  }
  const vEl = els.find((e) => e.name === 'vertex');
  const fEl = els.find((e) => e.name === 'face');
  if (!vEl || vEl.count > MODEL_LIMITS.vertices || (fEl && fEl.count > MODEL_LIMITS.faces)) throw new Bad();
  const pos: number[] = [];
  const tris: number[] = [];
  let at = headEnd + 'end_header'.length;
  while (b[at] === 13 || b[at] === 10) at++;
  if (format === 'ascii') {
    const lines = new TextDecoder().decode(b.subarray(at)).split(/\r?\n/).filter((l) => l.trim());
    let li = 0;
    for (const e of els)
      for (let i = 0; i < e.count; i++) {
        const w = (lines[li++] ?? '').trim().split(/\s+/).map(Number);
        if (e === vEl) {
          const x = e.props.findIndex((p) => p.name === 'x');
          pos.push(w[x], w[x + 1], w[x + 2]);
        } else if (e === fEl) {
          const n = w[0];
          for (let k = 2; k < n; k++) tris.push(w[1], w[k], w[k + 1]);
        }
      }
  } else if (format === 'binary_little_endian') {
    const dv = new DataView(b.buffer, b.byteOffset, b.byteLength);
    const read = (t: string) => {
      const s = SIZES[t];
      if (!s) throw new Bad();
      const v = t.startsWith('float') ? (s === 8 ? dv.getFloat64(at, true) : dv.getFloat32(at, true)) : t === 'double' ? dv.getFloat64(at, true) : s === 1 ? (t.startsWith('u') ? dv.getUint8(at) : dv.getInt8(at)) : s === 2 ? (t.startsWith('u') ? dv.getUint16(at, true) : dv.getInt16(at, true)) : t.startsWith('u') ? dv.getUint32(at, true) : dv.getInt32(at, true);
      at += s;
      return v;
    };
    for (const e of els)
      for (let i = 0; i < e.count; i++) {
        const vals: Record<string, number> = {};
        let face: number[] | null = null;
        for (const p of e.props) {
          if (p.list) {
            const n = read(p.list[0]);
            const ix: number[] = [];
            for (let k = 0; k < n; k++) ix.push(read(p.list[1]));
            if (p.name === 'vertex_indices' || p.name === 'vertex_index') face = ix;
          } else vals[p.name] = read(p.type);
        }
        if (e === vEl) pos.push(vals.x, vals.y, vals.z);
        else if (e === fEl && face) for (let k = 1; k + 1 < face.length; k++) tris.push(face[0], face[k], face[k + 1]);
      }
  } else throw new Bad();
  if (pos.some((x) => !Number.isFinite(x))) throw new Bad();
  return mesh(pos, tris);
}

function indexOf(b: Uint8Array, s: string) {
  const t = new TextEncoder().encode(s);
  outer: for (let i = 0; i + t.length <= Math.min(b.length, 65536); i++) {
    for (let k = 0; k < t.length; k++) if (b[i + k] !== t[k]) continue outer;
    return i;
  }
  return -1;
}

/** Points of a 3D chart as tiny meshes' centres: drawn as dots. */
export type View = { yaw: number; pitch: number; zoom: number };

/** Draws the mesh (or dots) on `g` in a w by h box, lit from above left, farthest first. */
export function draw(g: CanvasRenderingContext2D, w: number, h: number, m: { pos: Float32Array; tris?: Uint32Array; inks?: string[] }, v: View, ink: [number, number, number], ground: string) {
  g.clearRect(0, 0, w, h);
  g.fillStyle = ground;
  g.fillRect(0, 0, w, h);
  const p = m.pos;
  let minX = Infinity, minY = Infinity, minZ = Infinity, maxX = -Infinity, maxY = -Infinity, maxZ = -Infinity;
  for (let i = 0; i < p.length; i += 3) {
    minX = Math.min(minX, p[i]); maxX = Math.max(maxX, p[i]);
    minY = Math.min(minY, p[i + 1]); maxY = Math.max(maxY, p[i + 1]);
    minZ = Math.min(minZ, p[i + 2]); maxZ = Math.max(maxZ, p[i + 2]);
  }
  const cx = (minX + maxX) / 2, cy = (minY + maxY) / 2, cz = (minZ + maxZ) / 2;
  const r = Math.max(maxX - minX, maxY - minY, maxZ - minZ) / 2 || 1;
  const s = (Math.min(w, h) * 0.42 * v.zoom) / r;
  const cyw = Math.cos(v.yaw), syw = Math.sin(v.yaw), cp = Math.cos(v.pitch), sp = Math.sin(v.pitch);
  const n = p.length / 3;
  const X = new Float32Array(n), Y = new Float32Array(n), Z = new Float32Array(n);
  for (let i = 0; i < n; i++) {
    const x = p[i * 3] - cx, y = p[i * 3 + 1] - cy, z = p[i * 3 + 2] - cz;
    const x1 = x * cyw + z * syw, z1 = -x * syw + z * cyw;
    const y2 = y * cp - z1 * sp, z2 = y * sp + z1 * cp;
    X[i] = w / 2 + x1 * s;
    Y[i] = h / 2 - y2 * s;
    Z[i] = z2;
  }
  if (!m.tris) {
    g.fillStyle = `rgb(${ink.join(',')})`;
    const order = Array.from({ length: n }, (_, i) => i).sort((a, b) => Z[a] - Z[b]);
    for (const i of order) {
      // Round 15: a 3D chart's point in its series' colour.
      if (m.inks) g.fillStyle = m.inks[i] ?? g.fillStyle;
      g.globalAlpha = 0.55 + 0.45 * ((Z[i] / r + 1) / 2);
      g.fillRect(X[i] - 3, Y[i] - 3, 6, 6);
    }
    g.globalAlpha = 1;
    return;
  }
  const t = m.tris;
  const faces = Math.min(t.length / 3, MODEL_LIMITS.drawn);
  const step = t.length / 3 / faces;
  const order: number[] = [];
  const depth = new Float32Array(faces);
  for (let k = 0; k < faces; k++) {
    const f = Math.floor(k * step) * 3;
    depth[k] = Z[t[f]] + Z[t[f + 1]] + Z[t[f + 2]];
    order.push(k);
  }
  order.sort((a, b) => depth[a] - depth[b]);
  const L = [-0.35, 0.55, 0.76];
  for (const k of order) {
    const f = Math.floor(k * step) * 3;
    const a = t[f], b = t[f + 1], c = t[f + 2];
    // The face's normal in view space, from its projected corners and their depths.
    const ux = X[b] - X[a], uy = -(Y[b] - Y[a]), uz = (Z[b] - Z[a]) * s;
    const vx = X[c] - X[a], vy = -(Y[c] - Y[a]), vz = (Z[c] - Z[a]) * s;
    let nx = uy * vz - uz * vy, ny = uz * vx - ux * vz, nz = ux * vy - uy * vx;
    const len = Math.hypot(nx, ny, nz) || 1;
    nx /= len; ny /= len; nz /= len;
    if (nz < 0) { nx = -nx; ny = -ny; nz = -nz; }
    const lit = 0.35 + 0.65 * Math.max(0, nx * L[0] + ny * L[1] + nz * L[2]);
    const col = `rgb(${Math.round(ink[0] * lit)},${Math.round(ink[1] * lit)},${Math.round(ink[2] * lit)})`;
    g.fillStyle = col;
    g.strokeStyle = col;
    g.beginPath();
    g.moveTo(X[a], Y[a]);
    g.lineTo(X[b], Y[b]);
    g.lineTo(X[c], Y[c]);
    g.closePath();
    g.fill();
    g.stroke();
  }
}

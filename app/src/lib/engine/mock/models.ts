// Round 15, lane visuals: made-up files for the MockEngine's threads (mock/reply.ts), all made here in code, none read
// or downloaded: two meshing spur gears as a GLB (18 and 10 teeth, a hub and a bore each, one part each with its own
// material), a gear as an OBJ with its .mtl, and the screenshots of a made-up sign-in page ("Tidepool") for a gallery.

type V3 = [number, number, number];

/** One gear: its outline round the axle (teeth sampled), extruded, with a raised hub and a bore. */
function gear(teeth: number, r: number, depth: number, thick: number, bore: number, hub: number): { pos: number[]; idx: number[] } {
  const pos: number[] = [];
  const idx: number[] = [];
  const N = teeth * 8;
  const outer: [number, number][] = [];
  for (let i = 0; i < N; i++) {
    const a = (i / N) * Math.PI * 2;
    const t = (i % 8) / 8;
    // A tooth: up its flank, across its top, down, then the root.
    const f = t < 0.15 ? t / 0.15 : t < 0.45 ? 1 : t < 0.6 ? 1 - (t - 0.45) / 0.15 : 0;
    const rr = r - depth + depth * f;
    outer.push([Math.cos(a) * rr, Math.sin(a) * rr]);
  }
  const ring = (rad: number): [number, number][] => outer.map((_, i) => [Math.cos((i / N) * Math.PI * 2) * rad, Math.sin((i / N) * Math.PI * 2) * rad]);
  const add = (p: V3) => (pos.push(...p), pos.length / 3 - 1);
  // A band between two outlines at heights y0 (inside) and y1, faces up or down.
  const band = (a: [number, number][], b: [number, number][], y: number, up: boolean) => {
    const ia = a.map(([x, z]) => add([x, y, z]));
    const ib = b.map(([x, z]) => add([x, y, z]));
    for (let i = 0; i < N; i++) {
      const j = (i + 1) % N;
      if (up) idx.push(ia[i], ib[i], ib[j], ia[i], ib[j], ia[j]);
      else idx.push(ia[i], ib[j], ib[i], ia[i], ia[j], ib[j]);
    }
  };
  const wall = (a: [number, number][], y0: number, y1: number, out: boolean) => {
    const lo = a.map(([x, z]) => add([x, y0, z]));
    const hi = a.map(([x, z]) => add([x, y1, z]));
    for (let i = 0; i < N; i++) {
      const j = (i + 1) % N;
      if (out) idx.push(lo[i], hi[j], hi[i], lo[i], lo[j], hi[j]);
      else idx.push(lo[i], hi[i], hi[j], lo[i], hi[j], lo[j]);
    }
  };
  const holeR = ring(bore),
    hubR = ring(hub);
  // The plate: top (with the hub's foot) and bottom, its rim and its bore.
  band(hubR, outer, thick, true);
  band(holeR, outer, 0, false);
  wall(outer, 0, thick, true);
  // The hub: a raised ring round the bore.
  const top = thick * 1.7;
  band(holeR, hubR, top, true);
  wall(hubR, thick, top, true);
  wall(holeR, 0, top, false);
  return { pos, idx };
}

function pad4(u: Uint8Array, fill = 0) {
  const n = (4 - (u.length % 4)) % 4;
  if (!n) return u;
  const o = new Uint8Array(u.length + n).fill(fill);
  o.set(u);
  return o;
}

/** A GLB of the two gears, made the way an agent's tool would write it. */
export function gearsGlb(): Uint8Array {
  const a = gear(18, 1.0, 0.16, 0.3, 0.14, 0.34);
  const b = gear(10, 0.58, 0.16, 0.3, 0.14, 0.24);
  const parts = [a, b];
  const chunks: Uint8Array[] = [];
  const views: object[] = [];
  const accessors: object[] = [];
  let off = 0;
  for (const p of parts) {
    const P = new Float32Array(p.pos);
    const I = new Uint32Array(p.idx);
    const min = [0, 1, 2].map((k) => Math.min(...p.pos.filter((_, i) => i % 3 === k)));
    const max = [0, 1, 2].map((k) => Math.max(...p.pos.filter((_, i) => i % 3 === k)));
    views.push({ buffer: 0, byteOffset: off, byteLength: P.byteLength, target: 34962 });
    accessors.push({ bufferView: views.length - 1, componentType: 5126, count: P.length / 3, type: 'VEC3', min, max });
    chunks.push(new Uint8Array(P.buffer));
    off += P.byteLength;
    views.push({ buffer: 0, byteOffset: off, byteLength: I.byteLength, target: 34963 });
    accessors.push({ bufferView: views.length - 1, componentType: 5125, count: I.length, type: 'SCALAR' });
    chunks.push(new Uint8Array(I.buffer));
    off += I.byteLength;
  }
  const json = {
    asset: { version: '2.0', generator: 'Lumen Next MockEngine' },
    scene: 0,
    scenes: [{ nodes: [0, 1] }],
    nodes: [
      { name: 'Large gear, 18 teeth', mesh: 0 },
      // Turned half a tooth so the teeth mesh.
      { name: 'Small gear, 10 teeth', mesh: 1, translation: [1.48, 0, 0], rotation: [0, Math.sin(Math.PI / 20), 0, Math.cos(Math.PI / 20)] },
    ],
    meshes: [
      { name: 'Large gear', primitives: [{ attributes: { POSITION: 0 }, indices: 1, material: 0 }] },
      { name: 'Small gear', primitives: [{ attributes: { POSITION: 2 }, indices: 3, material: 1 }] },
    ],
    materials: [
      { name: 'Steel', pbrMetallicRoughness: { baseColorFactor: [0.62, 0.65, 0.69, 1], metallicFactor: 0.6 } },
      { name: 'Teal', pbrMetallicRoughness: { baseColorFactor: [0.08, 0.48, 0.44, 1] } },
    ],
    buffers: [{ byteLength: off }],
    bufferViews: views,
    accessors,
  };
  const j = pad4(new TextEncoder().encode(JSON.stringify(json)), 0x20);
  const bin = new Uint8Array(off);
  let o = 0;
  for (const c of chunks) bin.set(c, o), (o += c.length);
  const total = 12 + 8 + j.length + 8 + bin.length;
  const out = new Uint8Array(total);
  const dv = new DataView(out.buffer);
  dv.setUint32(0, 0x46546c67, true);
  dv.setUint32(4, 2, true);
  dv.setUint32(8, total, true);
  dv.setUint32(12, j.length, true);
  dv.setUint32(16, 0x4e4f534a, true);
  out.set(j, 20);
  dv.setUint32(20 + j.length, bin.length, true);
  dv.setUint32(24 + j.length, 0x004e4942, true);
  out.set(bin, 28 + j.length);
  return out;
}

/** A gear as an OBJ in two groups with a material each, and its .mtl. */
export function gearObj(): { obj: string; mtl: string } {
  const g = gear(12, 1, 0.18, 0.35, 0.2, 0.4);
  const lines = ['# A gear the agent made', 'mtllib gear.mtl', 'o Gear'];
  for (let i = 0; i < g.pos.length; i += 3) lines.push(`v ${g.pos[i].toFixed(4)} ${g.pos[i + 1].toFixed(4)} ${g.pos[i + 2].toFixed(4)}`);
  const half = Math.floor(g.idx.length / 6) * 3;
  lines.push('usemtl Brass');
  for (let i = 0; i < half; i += 3) lines.push(`f ${g.idx[i] + 1} ${g.idx[i + 1] + 1} ${g.idx[i + 2] + 1}`);
  lines.push('g Hub', 'usemtl Teal');
  for (let i = half; i < g.idx.length; i += 3) lines.push(`f ${g.idx[i] + 1} ${g.idx[i + 1] + 1} ${g.idx[i + 2] + 1}`);
  return { obj: lines.join('\n') + '\n', mtl: 'newmtl Brass\nKd 0.78 0.62 0.30\nnewmtl Teal\nKd 0.08 0.48 0.44\n' };
}

/** A screenshot of the made-up sign-in page, by its file's name: light or dark, a computer's or a phone's. */
export function shot(name: string): HTMLCanvasElement {
  const dark = /dark/.test(name),
    phone = /phone/.test(name),
    wrong = /wrong/.test(name);
  const c = document.createElement('canvas');
  c.width = phone ? 390 : 960;
  c.height = phone ? 760 : 600;
  const g = c.getContext('2d')!;
  const ink = dark ? '#e8edf2' : '#102030';
  g.fillStyle = dark ? '#0d1520' : '#eef2f5';
  g.fillRect(0, 0, c.width, c.height);
  const w = phone ? 330 : 400,
    h = 330,
    x = (c.width - w) / 2,
    y = (c.height - h) / 2;
  g.fillStyle = dark ? '#16212e' : '#ffffff';
  g.beginPath();
  g.roundRect(x, y, w, h, 16);
  g.fill();
  g.fillStyle = '#16867a';
  g.beginPath();
  g.roundRect(x + 28, y + 28, 30, 30, 8);
  g.fill();
  g.fillStyle = ink;
  g.font = '700 20px sans-serif';
  g.fillText('Tidepool', x + 68, y + 50);
  g.font = '700 24px sans-serif';
  g.fillText(wrong ? 'Check your email' : 'Welcome back', x + 28, y + 104);
  g.font = '15px sans-serif';
  g.fillStyle = dark ? '#9fb0c0' : '#5a6b7a';
  g.fillText(wrong ? 'That code did not work. Try again.' : 'Sign in to see your tides and trips.', x + 28, y + 132);
  g.strokeStyle = wrong ? '#d9443a' : dark ? '#2e3d4d' : '#cfd8df';
  g.lineWidth = 2;
  g.beginPath();
  g.roundRect(x + 28, y + 160, w - 56, 46, 10);
  g.stroke();
  g.fillStyle = '#16867a';
  g.beginPath();
  g.roundRect(x + 28, y + 232, w - 56, 46, 23);
  g.fill();
  g.fillStyle = '#ffffff';
  g.font = '600 16px sans-serif';
  g.fillText('Continue', x + w / 2 - 34, y + 261);
  return c;
}

// Round 15, lane visuals (part 7; Sam: "lumens small viewer if it works cross platform"): Lumen's own small 3D viewer,
// on WebGL 1 with two extensions every webview Tauri uses has (WKWebView, WebView2, WebKitGTK, Android's WebView):
// OES_standard_derivatives (each face lit by its own slope, so no normals are needed or kept) and
// OES_element_index_uint (more than 65,535 corners in a part). Three lights (a key from above left, a fill, a rim from
// behind), each part in its colour, a floor grid and a soft contact shadow under the model, and a wire frame on
// demand. It draws only when asked (a turn, a zoom, a size): nothing runs while it is still. Anything it can't do
// (no WebGL, an extension missing, a context lost) is `null` from `viewer`, and the card draws on the 2D canvas.
import type { Part } from './model';

export type Look = { yaw: number; pitch: number; zoom: number; panX: number; panY: number };
export type Colours = { ground: [number, number, number]; grid: [number, number, number, number]; shadow: number; ink: [number, number, number]; accent: [number, number, number]; edge: [number, number, number, number] };
export type Viewer = {
  draw(look: Look, w: number, h: number, dpr: number, shown: boolean[], wire: boolean): void;
  /** The rotation alone, for the axes' mark. */
  axes(look: Look): { x: [number, number]; y: [number, number]; z: [number, number] };
  dispose(): void;
  lost(): boolean;
  /** Faces drawn. */
  faces: number;
};

const VS = `attribute vec3 p;uniform mat4 mv;uniform mat4 pr;varying vec3 vp;void main(){vec4 q=mv*vec4(p,1.);vp=q.xyz;gl_Position=pr*q;}`;
const FS = `#extension GL_OES_standard_derivatives : enable
precision mediump float;varying vec3 vp;uniform vec4 col;uniform float plain;
void main(){if(plain>.5){gl_FragColor=col;return;}vec3 n=normalize(cross(dFdx(vp),dFdy(vp)));
vec3 k=normalize(vec3(-.45,.75,.55));vec3 f=normalize(vec3(.7,.15,.45));vec3 v=normalize(-vp);
float d=max(dot(n,k),0.)*.72+max(dot(n,f),0.)*.22;float rim=pow(1.-max(dot(n,v),0.),3.)*.28;
vec3 h=normalize(k+v);float sp=pow(max(dot(n,h),0.),32.)*.18;
gl_FragColor=vec4(col.rgb*(.30+d)+vec3(rim+sp),col.a);}`;
// The contact shadow: a disc on the floor, darkest in the middle.
const SVS = `attribute vec2 p;uniform mat4 mv;uniform mat4 pr;uniform vec3 c;uniform float r;varying vec2 u;void main(){u=p;gl_Position=pr*mv*vec4(c.x+p.x*r,c.y,c.z+p.y*r,1.);}`;
const SFS = `precision mediump float;varying vec2 u;uniform float a;void main(){float d=length(u);gl_FragColor=vec4(0.,0.,0.,a*smoothstep(1.,0.,d)*smoothstep(1.,.2,d));}`;

function shader(gl: WebGLRenderingContext, vs: string, fs: string) {
  const prog = gl.createProgram();
  if (!prog) return null;
  for (const [type, src] of [[gl.VERTEX_SHADER, vs], [gl.FRAGMENT_SHADER, fs]] as const) {
    const s = gl.createShader(type);
    if (!s) return null;
    gl.shaderSource(s, src);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) return null;
    gl.attachShader(prog, s);
  }
  gl.linkProgram(prog);
  return gl.getProgramParameter(prog, gl.LINK_STATUS) ? prog : null;
}

/** The box round every part: its centre, its radius and its floor. */
export function bounds(parts: Part[]) {
  let a = [Infinity, Infinity, Infinity],
    b = [-Infinity, -Infinity, -Infinity];
  for (const p of parts)
    for (let i = 0; i < p.pos.length; i += 3)
      for (let k = 0; k < 3; k++) {
        const v = p.pos[i + k];
        if (v < a[k]) a[k] = v;
        if (v > b[k]) b[k] = v;
      }
  const c = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2];
  const r = Math.max(b[0] - a[0], b[1] - a[1], b[2] - a[2]) / 2 || 1;
  return { c, r, floor: a[1] };
}

export function viewer(canvas: HTMLCanvasElement, parts: Part[], colours: Colours): Viewer | null {
  let gl: WebGLRenderingContext | null = null;
  try {
    gl = canvas.getContext('webgl', { antialias: true, alpha: false, preserveDrawingBuffer: true, powerPreference: 'low-power' }) as WebGLRenderingContext | null;
  } catch {
    gl = null;
  }
  if (!gl || !gl.getExtension('OES_standard_derivatives')) return null;
  const big = !!gl.getExtension('OES_element_index_uint');
  const prog = shader(gl, VS, FS),
    sprog = shader(gl, SVS, SFS);
  if (!prog || !sprog) return null;
  let lost = false;
  canvas.addEventListener('webglcontextlost', () => (lost = true), { once: true });
  const { c, r, floor } = bounds(parts);
  // Every part's corners and triangles, kept on the graphics card; the page keeps none of them after this.
  type GPart = { pos: WebGLBuffer; idx: WebGLBuffer; n: number; edges: WebGLBuffer | null; en: number; col: [number, number, number, number] };
  const shared = new Map<Float32Array, WebGLBuffer>();
  const gparts: GPart[] = [];
  let faces = 0;
  for (const [k, p] of parts.entries()) {
    const verts = p.pos.length / 3;
    if (verts > 65535 && !big) return null;
    let pos = shared.get(p.pos);
    if (!pos) {
      pos = gl.createBuffer()!;
      gl.bindBuffer(gl.ARRAY_BUFFER, pos);
      gl.bufferData(gl.ARRAY_BUFFER, p.pos, gl.STATIC_DRAW);
      shared.set(p.pos, pos);
    }
    const idx = gl.createBuffer()!;
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, idx);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, big ? p.tris : Uint16Array.from(p.tris), gl.STATIC_DRAW);
    faces += p.tris.length / 3;
    const tone = p.colour ?? (k === 0 || parts.length === 1 ? [...colours.ink, 1] : k % 2 ? [...colours.accent, 1] : [...colours.ink, 1]);
    gparts.push({ pos, idx, n: p.tris.length, edges: null, en: 0, col: tone as [number, number, number, number] });
  }
  const quad = gl.createBuffer()!;
  gl.bindBuffer(gl.ARRAY_BUFFER, quad);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
  // The floor's grid: 12 by 12 squares round the model, on its lowest point.
  const G = 12,
    span = r * 2.6;
  const lines: number[] = [];
  for (let i = 0; i <= G; i++) {
    const t = -span / 2 + (span * i) / G;
    lines.push(c[0] + t, floor, c[2] - span / 2, c[0] + t, floor, c[2] + span / 2, c[0] - span / 2, floor, c[2] + t, c[0] + span / 2, floor, c[2] + t);
  }
  const grid = gl.createBuffer()!;
  gl.bindBuffer(gl.ARRAY_BUFFER, grid);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(lines), gl.STATIC_DRAW);
  const gridN = lines.length / 3;

  const loc = { p: gl.getAttribLocation(prog, 'p'), mv: gl.getUniformLocation(prog, 'mv'), pr: gl.getUniformLocation(prog, 'pr'), col: gl.getUniformLocation(prog, 'col'), flat: gl.getUniformLocation(prog, 'plain') };
  const sloc = { p: gl.getAttribLocation(sprog, 'p'), mv: gl.getUniformLocation(sprog, 'mv'), pr: gl.getUniformLocation(sprog, 'pr'), c: gl.getUniformLocation(sprog, 'c'), r: gl.getUniformLocation(sprog, 'r'), a: gl.getUniformLocation(sprog, 'a') };

  function edgesOf(p: Part, g: GPart) {
    // A wire frame's lines, built the first time it is asked for; at most 500,000 faces' worth.
    const t = p.tris;
    const n = Math.min(t.length / 3, 500_000);
    const e = big ? new Uint32Array(n * 6) : new Uint16Array(n * 6);
    for (let f = 0; f < n; f++) {
      const a = t[f * 3], b = t[f * 3 + 1], d = t[f * 3 + 2];
      e.set([a, b, b, d, d, a], f * 6);
    }
    g.edges = gl!.createBuffer()!;
    gl!.bindBuffer(gl!.ELEMENT_ARRAY_BUFFER, g.edges);
    gl!.bufferData(gl!.ELEMENT_ARRAY_BUFFER, e, gl!.STATIC_DRAW);
    g.en = e.length;
  }
  const rot = (look: Look) => {
    const cy = Math.cos(look.yaw), sy = Math.sin(look.yaw), cp = Math.cos(look.pitch), sp = Math.sin(look.pitch);
    // Turn about the up axis, then tip toward the eye.
    return [cy, sp * sy, -cp * sy, 0, 0, cp, sp, 0, sy, -sp * cy, cp * cy, 0];
  };
  function matrices(look: Look, w: number, h: number) {
    const R = rot(look);
    const dist = (r * 2.9) / look.zoom;
    const mv = new Float32Array(16);
    // mv = T(pan, -dist) · R · T(-c)
    for (let col = 0; col < 3; col++) for (let row = 0; row < 3; row++) mv[col * 4 + row] = R[col * 4 + row];
    const t = [-c[0], -c[1], -c[2]];
    mv[12] = R[0] * t[0] + R[4] * t[1] + R[8] * t[2] + look.panX * r;
    mv[13] = R[1] * t[0] + R[5] * t[1] + R[9] * t[2] + look.panY * r;
    mv[14] = R[2] * t[0] + R[6] * t[1] + R[10] * t[2] - dist;
    mv[15] = 1;
    const fov = 0.62,
      f = 1 / Math.tan(fov / 2),
      near = Math.max(dist - r * 4, r * 0.01),
      far = dist + r * 6;
    const pr = new Float32Array([f / (w / h), 0, 0, 0, 0, f, 0, 0, 0, 0, (far + near) / (near - far), -1, 0, 0, (2 * far * near) / (near - far), 0]);
    return { mv, pr };
  }
  return {
    faces,
    lost: () => lost || !!gl?.isContextLost(),
    axes(look) {
      const R = rot(look);
      return { x: [R[0], -R[1]], y: [R[4], -R[5]], z: [R[8], -R[9]] };
    },
    draw(look, w, h, dpr, shown, wire) {
      if (!gl || lost) return;
      const W = Math.max(1, Math.round(w * dpr)),
        H = Math.max(1, Math.round(h * dpr));
      if (canvas.width !== W || canvas.height !== H) (canvas.width = W), (canvas.height = H);
      gl.viewport(0, 0, W, H);
      const [gr, gg, gb] = colours.ground;
      gl.clearColor(gr, gg, gb, 1);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      const { mv, pr } = matrices(look, w, h);
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
      // The floor first, under everything, never hiding the model.
      gl.disable(gl.DEPTH_TEST);
      gl.useProgram(sprog);
      gl.bindBuffer(gl.ARRAY_BUFFER, quad);
      gl.enableVertexAttribArray(sloc.p);
      gl.vertexAttribPointer(sloc.p, 2, gl.FLOAT, false, 0, 0);
      gl.uniformMatrix4fv(sloc.mv, false, mv);
      gl.uniformMatrix4fv(sloc.pr, false, pr);
      gl.uniform3f(sloc.c, c[0], floor, c[2]);
      gl.uniform1f(sloc.r, r * 1.05);
      gl.uniform1f(sloc.a, colours.shadow);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
      gl.disableVertexAttribArray(sloc.p);
      gl.useProgram(prog);
      gl.uniformMatrix4fv(loc.mv, false, mv);
      gl.uniformMatrix4fv(loc.pr, false, pr);
      gl.enableVertexAttribArray(loc.p);
      gl.bindBuffer(gl.ARRAY_BUFFER, grid);
      gl.vertexAttribPointer(loc.p, 3, gl.FLOAT, false, 0, 0);
      gl.uniform4fv(loc.col, colours.grid);
      gl.uniform1f(loc.flat, 1);
      gl.drawArrays(gl.LINES, 0, gridN);
      gl.enable(gl.DEPTH_TEST);
      gl.depthFunc(gl.LEQUAL);
      const type = big ? gl.UNSIGNED_INT : gl.UNSIGNED_SHORT;
      // Opaque parts, then see-through ones.
      const order = gparts.map((_, i) => i).sort((a, b) => (gparts[a].col[3] < 1 ? 1 : 0) - (gparts[b].col[3] < 1 ? 1 : 0));
      for (const i of order) {
        const g = gparts[i];
        if (shown[i] === false) continue;
        gl.bindBuffer(gl.ARRAY_BUFFER, g.pos);
        gl.vertexAttribPointer(loc.p, 3, gl.FLOAT, false, 0, 0);
        gl.uniform1f(loc.flat, 0);
        gl.uniform4fv(loc.col, g.col);
        gl.enable(gl.POLYGON_OFFSET_FILL);
        gl.polygonOffset(1, 1);
        gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, g.idx);
        gl.drawElements(gl.TRIANGLES, g.n, type, 0);
        gl.disable(gl.POLYGON_OFFSET_FILL);
        if (wire) {
          if (!g.edges) edgesOf(parts[i], g);
          gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, g.edges);
          gl.uniform1f(loc.flat, 1);
          gl.uniform4fv(loc.col, colours.edge);
          gl.drawElements(gl.LINES, g.en, type, 0);
        }
      }
      gl.disableVertexAttribArray(loc.p);
    },
    dispose() {
      if (!gl) return;
      for (const g of gparts) {
        gl.deleteBuffer(g.idx);
        if (g.edges) gl.deleteBuffer(g.edges);
      }
      for (const b of shared.values()) gl.deleteBuffer(b);
      gl.deleteBuffer(quad);
      gl.deleteBuffer(grid);
      gl.getExtension('WEBGL_lose_context')?.loseContext();
      gl = null;
    },
  };
}

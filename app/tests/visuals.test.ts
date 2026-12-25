// Round 15, lane visuals: the readers behind the rich visuals. Mermaid beyond flowcharts (sequence, class, state, ER,
// Gantt, pie, mind map, timeline), glTF and GLB, OBJ with its materials, a chart's rows for its Table and Copy, the
// series' colours, and the links a map's place opens. The drawing is checked in the browser (checks/r15visuals.mjs).
import { describe, expect, it } from 'vitest';
import { readMermaid, sequence, gantt } from '../src/lib/markdown/mermaid-more';
import { readGltf, Packed } from '../src/lib/markdown/gltf';
import { readParts, mtlOf } from '../src/lib/markdown/model';
import { colourOf, readVisual, rowsOf, tsv } from '../src/lib/markdown/visual';
import { placeLink } from '../src/lib/markdown/maps';
import { gearsGlb, gearObj } from '../src/lib/engine/mock/models';

describe('Mermaid beyond flowcharts', () => {
  it('reads a sequence diagram: participants, messages and their kinds, notes and frames', () => {
    const r = readMermaid('sequenceDiagram\n  actor U as You\n  participant A as App\n  U->>A: Sign in\n  A-->>U: A code\n  Note over U,A: Six digits\n  loop Three tries\n    U->>A: The code\n  end\n  A-)A: Keep the session');
    expect(r?.kind).toBe('sequence');
    if (r?.kind !== 'sequence') return;
    expect(r.seq.actors.map((a) => [a.id, a.label, a.person])).toEqual([['U', 'You', true], ['A', 'App', false]]);
    const msgs = r.seq.rows.filter((x) => x.k === 'msg');
    expect(msgs.map((m) => m.k === 'msg' && [m.from, m.to, m.dashed, m.head])).toEqual([['U', 'A', false, 'arrow'], ['A', 'U', true, 'arrow'], ['U', 'A', false, 'arrow'], ['A', 'A', false, 'open']]);
    expect(r.seq.rows.map((x) => x.k)).toEqual(['msg', 'msg', 'note', 'open', 'msg', 'close', 'msg']);
  });
  it('closes frames left open and caps a long one', () => {
    const s = sequence('sequenceDiagram\nalt a\nA->>B: x\nelse b\nB->>A: y');
    expect(s.rows.map((x) => x.k)).toEqual(['open', 'msg', 'else', 'msg', 'close']);
    expect(sequence('sequenceDiagram\n' + 'A->>B: x\n'.repeat(1000)).rows.length).toBe(400);
  });
  it('reads a class diagram into boxes with members and the kinds of line', () => {
    const r = readMermaid('classDiagram\n  class Animal {\n    +String name\n    +eat()\n  }\n  Animal <|-- Duck\n  Duck *-- Wing : has\n  Duck : +swim()');
    expect(r?.kind).toBe('class');
    if (!r || !('graph' in r)) return;
    const g = r.graph;
    expect(g.nodes.find((n) => n.id === 'Animal')?.lines).toEqual(['+String name', '+eat()']);
    expect(g.nodes.find((n) => n.id === 'Duck')?.lines).toEqual(['+swim()']);
    expect(g.edges.map((e) => [e.from, e.to, e.tail, e.head, e.label ?? ''])).toEqual([['Animal', 'Duck', 'tri', 'none', ''], ['Duck', 'Wing', 'dia', 'none', 'has']]);
  });
  it('reads a state diagram, with its start and its end', () => {
    const r = readMermaid('stateDiagram-v2\n  [*] --> Idle\n  Idle --> Working : a message\n  Working --> Idle\n  Working --> [*]');
    expect(r?.kind).toBe('state');
    if (!r || !('graph' in r)) return;
    expect(r.graph.nodes.map((n) => n.shape)).toEqual(['start', 'round', 'round', 'end']);
    expect(r.graph.edges.find((e) => e.label)?.label).toBe('a message');
  });
  it('reads an ER diagram: entities with their fields, and how many to how many', () => {
    const r = readMermaid('erDiagram\n  CUSTOMER ||--o{ ORDER : places\n  ORDER {\n    string id PK\n    int total\n  }');
    expect(r?.kind).toBe('er');
    if (!r || !('graph' in r)) return;
    expect(r.graph.edges[0].label).toBe('places, one to zero or more');
    expect(r.graph.nodes.find((n) => n.id === 'ORDER')?.lines).toEqual(['id string PK', 'total int']);
  });
  it('reads a mind map by its indentation', () => {
    const r = readMermaid('mindmap\n  root((Lumen))\n    Apps\n      Mac\n      Phone\n    Engine');
    expect(r?.kind).toBe('mindmap');
    if (!r || !('graph' in r)) return;
    expect(r.graph.nodes.map((n) => n.label)).toEqual(['Lumen', 'Apps', 'Mac', 'Phone', 'Engine']);
    expect(r.graph.edges.map((e) => `${e.from}>${e.to}`)).toEqual(['m0>m1', 'm1>m2', 'm1>m3', 'm0>m4']);
  });
  it('reads a Gantt chart: dates, lengths, after, sections and tags', () => {
    const g = gantt('gantt\n  title Release\n  dateFormat YYYY-MM-DD\n  section Build\n  Engine :done, e1, 2026-12-01, 3d\n  Apps :active, a1, after e1, 2d\n  section Ship\n  Sign :crit, 2026-12-07, 2026-12-08\n  Out :milestone, after a1, 0d');
    expect(g.title).toBe('Release');
    const day = 86_400_000;
    expect(g.tasks.map((t) => [t.name, t.section, t.tag, (t.to - t.from) / day])).toEqual([['Engine', 'Build', 'done', 3], ['Apps', 'Build', 'active', 2], ['Sign', 'Ship', 'crit', 1], ['Out', 'Ship', 'milestone', 0]]);
    expect(g.tasks[1].from).toBe(g.tasks[0].to);
  });
  it('makes a pie and a timeline into a chart the app reads', () => {
    const p = readMermaid('pie title Where the time goes\n  "Compiling" : 54\n  "Linking" : 21');
    expect(p?.kind).toBe('pie');
    if (p?.kind === 'pie') expect(readVisual(p.chart)?.points.map((x) => [x.label, x.value])).toEqual([['Compiling', 54], ['Linking', 21]]);
    const t = readMermaid('timeline\n  title Lumen\n  2025 : The first app\n  2026 : Lumen Next : The engine in Rust');
    if (t?.kind === 'timeline') expect(readVisual(t.chart)?.points.map((x) => [x.label, x.detail])).toEqual([['2025', 'The first app'], ['2026', 'Lumen Next, The engine in Rust']]);
    else throw new Error('no timeline');
  });
  it('still reads a flowchart, and says null for what it does not know', () => {
    expect(readMermaid('flowchart LR\n A --> B')?.kind).toBe('flowchart');
    expect(readMermaid('quadrantChart\n x-axis a')).toBeNull();
    expect(readMermaid('classDiagram')).toBeNull();
  });
});

describe('3D models', () => {
  it('reads a GLB into its parts, placed by their nodes, with their materials', async () => {
    const parts = await readGltf(gearsGlb());
    expect(parts.map((p) => p.name)).toEqual(['Large gear, 18 teeth', 'Small gear, 10 teeth']);
    expect(parts[1].colour).toEqual([0.08, 0.48, 0.44, 1]);
    // The small gear's node moves it 1.48 along x.
    const xs = (p: (typeof parts)[number]) => Array.from(p.pos).filter((_, i) => i % 3 === 0);
    expect(Math.min(...xs(parts[1]))).toBeGreaterThan(0.8);
    for (const p of parts) expect(Math.max(...p.tris)).toBeLessThan(p.pos.length / 3);
  });
  it('reads a .gltf with its buffer as data, and one beside it, and refuses Draco and a broken one', async () => {
    const glb = gearsGlb();
    const dv = new DataView(glb.buffer);
    const jl = dv.getUint32(12, true);
    const json = JSON.parse(new TextDecoder().decode(glb.subarray(20, 20 + jl)));
    const bin = glb.subarray(28 + jl);
    let s = '';
    for (const b of bin) s += String.fromCharCode(b);
    const inline = { ...json, buffers: [{ byteLength: bin.length, uri: 'data:application/octet-stream;base64,' + btoa(s) }] };
    expect((await readGltf(new TextEncoder().encode(JSON.stringify(inline)))).length).toBe(2);
    const asked: string[] = [];
    const beside = { ...json, buffers: [{ byteLength: bin.length, uri: 'gears.bin' }] };
    expect((await readGltf(new TextEncoder().encode(JSON.stringify(beside)), async (u) => (asked.push(u), bin))).length).toBe(2);
    expect(asked).toEqual(['gears.bin']);
    // Never a buffer on the web or outside its folder.
    const web = { ...json, buffers: [{ byteLength: bin.length, uri: 'https://example.invalid/x.bin' }] };
    await expect(readGltf(new TextEncoder().encode(JSON.stringify(web)), async () => bin)).rejects.toThrow();
    await expect(readGltf(new TextEncoder().encode(JSON.stringify({ ...json, extensionsRequired: ['KHR_draco_mesh_compression'] })))).rejects.toBeInstanceOf(Packed);
    await expect(readGltf(new TextEncoder().encode('glTF not really'))).rejects.toThrow();
  });
  it('reads an OBJ as parts, coloured by its .mtl, and an STL standing up', () => {
    const { obj, mtl } = gearObj();
    expect(mtlOf(obj)).toBe('gear.mtl');
    const parts = readParts('gear.obj', new TextEncoder().encode(obj), mtl)!;
    expect(parts.map((p) => [p.name, p.colour?.slice(0, 3)])).toEqual([['Gear', [0.78, 0.62, 0.3]], ['Hub', [0.08, 0.48, 0.44]]]);
    expect(parts[0].pos).toBe(parts[1].pos);
    const noMtl = readParts('gear.obj', new TextEncoder().encode(obj), null)!;
    expect(noMtl.every((p) => p.colour === undefined)).toBe(true);
    const stl = readParts('a.stl', new TextEncoder().encode('solid x\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 0 5\nendloop\nendfacet\nendsolid'))!;
    // Z up made Y up.
    expect(Array.from(stl[0].pos.slice(6, 9))).toEqual([0, 5, -0]);
    expect(readParts('x.obj', new TextEncoder().encode('v 0 0 0\nf 1 2 3\n'))).toBeNull();
  });
});

describe('charts', () => {
  it('gives a chart its rows for the Table view and Copy, cell by cell', () => {
    const s = readVisual(JSON.stringify({ type: 'bar', data: [{ label: 'Mac', value: 41, series: 'Before' }, { label: 'Mac', value: 18, series: 'After' }, { label: 'PC', value: 63, series: 'Before' }] }))!;
    expect(rowsOf(s)).toEqual({ head: ['', 'Before', 'After'], rows: [['Mac', '41', '18'], ['PC', '63', '']] });
    expect(tsv(rowsOf(s))).toBe('\tBefore\tAfter\nMac\t41\t18\nPC\t63\t');
    const one = readVisual(JSON.stringify({ type: 'line', unit: 's', data: [{ label: 'a\tb', value: 1 }] }))!;
    expect(tsv(rowsOf(one))).toBe('\ts\na b\t1');
  });
  it('keeps how many points a long chart had, and draws two series in the accent’s two tones', () => {
    const s = readVisual(JSON.stringify({ type: 'line', data: Array.from({ length: 5000 }, (_, i) => ({ label: String(i), value: i })) }))!;
    expect([s.points.length, s.total]).toEqual([2000, 5000]);
    expect([colourOf(0, 1), colourOf(0, 2), colourOf(1, 2), colourOf(2, 3)]).toEqual(['var(--color-acc)', 'var(--vc-before)', 'var(--color-acc)', 'var(--color-ser3)']);
  });
});

describe("a map's places", () => {
  it('opens each in the system’s maps app, and nothing that is not a place', () => {
    expect(placeLink('android', 50.11, 8.68, 'Frankfurt (main)')).toBe('geo:50.11,8.68?q=50.11,8.68(Frankfurt%20%28main%29)');
    expect(placeLink('mac', 35.68, 139.69, 'Tokyo')).toBe('https://maps.apple.com/?ll=35.68,139.69&q=Tokyo');
    expect(placeLink('windows', -33.87, 151.21)).toBe('https://www.openstreetmap.org/?mlat=-33.87&mlon=151.21#map=15/-33.87/151.21');
    expect(placeLink('linux', 91, 0)).toBeNull();
    expect(placeLink('mac', NaN, 0)).toBeNull();
    // A reply's words are only a query's value.
    expect(placeLink('mac', 1, 2, '&evil=1#x')).toBe('https://maps.apple.com/?ll=1,2&q=%26evil%3D1%23x');
  });
});

describe('file visuals with a missing type', () => {
  it('recovers the saved HTML preview with its title and requested height', () => {
    const saved = { height: 124, path: 'build/thread-previews/quiet-thread.html', title: 'Lumen · Minimal reply header' };
    expect(readVisual(JSON.stringify(saved))).toMatchObject({ ...saved, kind: 'html' });
  });
  it('recognizes supported local files and respects an explicit type', () => {
    for (const [path, kind] of [['C:\\project\\shot.PNG', 'image'], ['~/gear.glb', 'model'], ['a.htm', 'html']]) {
      expect(readVisual(JSON.stringify({ path }))?.kind).toBe(kind);
    }
    expect(readVisual('{"path":"demo.png","type":"table"}')?.kind).toBe('table');
  });
  it('leaves ambiguous, remote, incomplete and unsupported input unclassified', () => {
    for (const path of ['https://example.org/demo.html', '//example.org/demo.png', 'data:x.html', 'a.txt']) {
      expect(readVisual(JSON.stringify({ path }))).toBeNull();
    }
    for (const extra of [{ type: 'unknown' }, { type: null }, { data: [] }, { html: 'hello' }]) {
      expect(readVisual(JSON.stringify({ path: 'demo.html', ...extra }))).toBeNull();
    }
    expect(readVisual('{"path":"demo.html"')).toBeNull();
  });
});

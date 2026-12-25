// Round 17, lane visuals: the files Sam's picture 29 named from her home folder (`C:~/Documents/Certael/…`), made
// here in code: a ringed planet as an OBJ (a sphere and a flat ring, two parts) and a picture of a small universe on
// a canvas. Nothing is read from a disk or the network.

/** A ringed planet: a UV sphere of radius 1 and a ring from 1.4 to 2.2, tilted. */
export function planetObj(): string {
  const out: string[] = ['# A ringed planet the agent made', 'o Planet'];
  const lat = 18,
    lon = 32;
  for (let i = 0; i <= lat; i++) {
    const t = (i / lat) * Math.PI;
    for (let j = 0; j < lon; j++) {
      const p = (j / lon) * Math.PI * 2;
      out.push(`v ${(Math.sin(t) * Math.cos(p)).toFixed(4)} ${Math.cos(t).toFixed(4)} ${(Math.sin(t) * Math.sin(p)).toFixed(4)}`);
    }
  }
  const at = (i: number, j: number) => i * lon + (j % lon) + 1;
  for (let i = 0; i < lat; i++) for (let j = 0; j < lon; j++) out.push(`f ${at(i, j)} ${at(i + 1, j)} ${at(i + 1, j + 1)} ${at(i, j + 1)}`);
  out.push('o Ring');
  const base = (lat + 1) * lon;
  const seg = 64,
    tilt = 0.42;
  for (let j = 0; j < seg; j++) {
    const p = (j / seg) * Math.PI * 2;
    for (const r of [1.4, 2.2]) {
      const x = r * Math.cos(p),
        z = r * Math.sin(p);
      out.push(`v ${x.toFixed(4)} ${(-z * Math.sin(tilt)).toFixed(4)} ${(z * Math.cos(tilt)).toFixed(4)}`);
    }
  }
  for (let j = 0; j < seg; j++) {
    const a = base + j * 2 + 1,
      b = base + ((j + 1) % seg) * 2 + 1;
    out.push(`f ${a} ${a + 1} ${b + 1} ${b}`, `f ${a} ${b} ${b + 1} ${a + 1}`);
  }
  return out.join('\n') + '\n';
}

/** A picture of a small universe: stars, a nebula's glow, a ringed planet. */
export function universe(): HTMLCanvasElement {
  const c = document.createElement('canvas');
  c.width = 960;
  c.height = 540;
  const g = c.getContext('2d')!;
  g.fillStyle = '#070b18';
  g.fillRect(0, 0, c.width, c.height);
  const glow = g.createRadialGradient(640, 200, 10, 640, 200, 360);
  glow.addColorStop(0, 'rgba(150, 90, 220, 0.55)');
  glow.addColorStop(1, 'rgba(7, 11, 24, 0)');
  g.fillStyle = glow;
  g.fillRect(0, 0, c.width, c.height);
  let s = 7;
  const rnd = () => ((s = (s * 16807) % 2147483647) / 2147483647);
  for (let i = 0; i < 420; i++) {
    g.fillStyle = `rgba(255, 255, 255, ${0.3 + rnd() * 0.7})`;
    g.fillRect(rnd() * c.width, rnd() * c.height, rnd() < 0.08 ? 2 : 1, rnd() < 0.08 ? 2 : 1);
  }
  const body = g.createRadialGradient(300, 300, 10, 330, 330, 120);
  body.addColorStop(0, '#f3c27a');
  body.addColorStop(1, '#9a5a2a');
  g.fillStyle = body;
  g.beginPath();
  g.arc(330, 330, 110, 0, Math.PI * 2);
  g.fill();
  g.strokeStyle = 'rgba(240, 220, 180, 0.8)';
  g.lineWidth = 10;
  g.beginPath();
  g.ellipse(330, 330, 210, 46, -0.3, 0, Math.PI * 2);
  g.stroke();
  g.fillStyle = '#ffffff';
  g.font = '600 26px sans-serif';
  g.fillText('lumen-universe', 600, 470);
  return c;
}

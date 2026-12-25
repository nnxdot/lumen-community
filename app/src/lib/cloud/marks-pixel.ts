// Round 27 (Sam's 62): each cloud provider's mark under pixel icons (Phosphor), 9 by 9 on whole squares as the agents'
// pixel marks are (marks/phosphor.json): Hetzner's square with its H, DigitalOcean's ring with its steps, Azure's A.
// Drawn in the theme's own ink (CloudMark.svelte), never a colour of their own.
import type { CloudProvider } from '../protocol/types';
import { pixelPath } from '../marks/draw.svelte';

const ROWS: Record<CloudProvider, string[]> = {
  hetzner: ['#########', '#..###..#', '#..###..#', '#..###..#', '#.......#', '#..###..#', '#..###..#', '#..###..#', '#########'],
  digitalocean: ['..#####..', '.##...##.', '##.....##', '#.......#', '#.......#', '.......##', '...#####.', '..##.....', '##.......'],
  azure: ['...##....', '...###...', '..##.#...', '..##.##..', '.##...#..', '.##...##.', '##..####.', '##.######', '.........'],
};

/** Each provider's pixel mark as one path on a 9 by 9 grid. */
export const PIXEL = Object.fromEntries(Object.entries(ROWS).map(([k, r]) => [k, pixelPath(r)])) as Record<CloudProvider, string>;

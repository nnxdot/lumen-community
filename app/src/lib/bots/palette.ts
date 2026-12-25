import art from '../ui/blots.json';

export const FACE_COLOURS = ['#ad93fc','#f3a1cf','#75b4ff','#e5ca41','#44c8a1','#ffaf48','#ff8282','#93c959'] as const;
const legacy = ['#7c3aed','#6d52a8','#3a5aa8','#2b2f36','#3f7d5b','#9a6a1a','#b55a34','#a04a26','#56606b'];
export const blots = Object.keys(art) as (keyof typeof art)[];
export function expression(value: string | undefined, mark: string): keyof typeof art {
  if (value && Object.hasOwn(art,value)) return value as keyof typeof art;
  switch (mark.toUpperCase()) {
    case 'LM': case 'L': return 'wink';
    case 'SC': case 'S': return 'mlem';
    case 'P': return 'sly';
    case 'E': return 'hehe';
    default: return blots[Array.from(mark).reduce((n,c) => (n*31+c.charCodeAt(0))>>>0,0)%blots.length];
  }
}
export function tint(color: string) {
  const i = legacy.indexOf(color.toLowerCase());
  if (i >= 0) return FACE_COLOURS[i] ?? '#aab2bd';
  if (!/^#[a-f0-9]{6}$/i.test(color)) return FACE_COLOURS[0];
  const [r,g,b] = [1,3,5].map(i => parseInt(color.slice(i,i+2),16));
  return r*.299+g*.587+b*.114 < 125 ? `color-mix(in srgb, ${color} 55%, white)` : color;
}

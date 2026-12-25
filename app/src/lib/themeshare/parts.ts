// Round 18 (lane makeit): Make it yours' own parts (the font keys, the icon tiles, the theme's details), loaded once,
// as the card first opens, so they stay out of Settings' first load.
let p: Promise<[typeof import('./FontKeys.svelte'), typeof import('./IconTiles.svelte'), typeof import('./ThemeShare.svelte')]> | null = null;
export const makeParts = () => (p ??= Promise.all([import('./FontKeys.svelte'), import('./IconTiles.svelte'), import('./ThemeShare.svelte')]));

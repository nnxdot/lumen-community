// What of Side by Side (SHELL-11, PANELS-50) is in the first script: which threads it shows. The detail draws them in
// place of one thread when there are any (split.svelte.ts has the rest).
// Round 28 (item 108, way B): `on` is the chosen column, whose tab in the window's bar is lit (the column last pressed
// or typed in, or whose tab was pressed).
export const split = $state({ ids: [] as string[], grid: false, on: null as string | null });

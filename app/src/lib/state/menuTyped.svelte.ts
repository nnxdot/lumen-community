// Letters typed after Ctrl K before the command menu's search box has focus: the menu mounts (and on its first
// opening loads) and focuses its box a moment later, up to a second on a busy machine, and a key pressed in that gap
// landed on the page and was lost ("ightly build"). keys.ts keeps them here; the menu takes them into its search.
export const menuTyped = $state({ text: '' });

// Whether the dark theme is on the page now (polish 26), for the few colours worked out in script rather than in CSS:
// an agent's name in its colour, the terminal's palette. It follows the root's data-theme, whoever sets it (the
// theme's own choice, Match the system, a checker), by one observer: nothing runs at rest.
export const look = $state({ dark: typeof document !== 'undefined' && document.documentElement.getAttribute('data-theme') === 'dark' });

let watching = false;
/** Starts following the root's theme (once; src/lib/theme.ts calls it at start). */
export function watchLook() {
  if (watching || typeof document === 'undefined' || typeof MutationObserver === 'undefined') return;
  watching = true;
  const root = document.documentElement;
  // THEMES.md: data-mode follows data-theme, whoever sets it (the contract's attribute beside today's).
  const read = () => {
    look.dark = root.getAttribute('data-theme') === 'dark';
    if (root.getAttribute('data-mode') !== (look.dark ? 'dark' : 'light')) root.setAttribute('data-mode', look.dark ? 'dark' : 'light');
  };
  read();
  new MutationObserver(read).observe(root, { attributes: true, attributeFilter: ['data-theme'] });
}

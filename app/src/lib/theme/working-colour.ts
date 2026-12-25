// Resolve the active badge against the actual theme after accent overrides.
// Existing themes may have intentionally neutral accents. Preserve their
// palette, but choose another readable ink if work would look stopped.
import { contrast, parseColour } from './colour';

export function workingColour(get: (key: string) => string) {
  const muted = parseColour(get('m1'));
  for (const [ink, face] of [['work', 'acc-pale'], ['acc-tx', 'acc-pale'], ['ask', 'askbg'], ['green', 'greenbg'], ['tx', 's2']]) {
    const text = parseColour(get(ink));
    if (!text || !muted || Math.hypot(text[0]-muted[0], text[1]-muted[1], text[2]-muted[2]) < 48) continue;
    if ([face, 'ground-list', 'ground-detail', 'pop'].every(key => {
      const bg = parseColour(get(key));
      return !bg || contrast(text, bg) >= 4.5;
    })) return [ink, face];
  }
  return ['acc-tx', 'acc-pale'];
}

export function watchWorkingColour() {
  const root = document.documentElement;
  function update() {
    const css = getComputedStyle(root);
    const [ink, bg] = workingColour(k => css.getPropertyValue('--color-' + k).trim());
    root.style.setProperty('--thread-working', 'var(--color-' + ink + ')');
    root.style.setProperty('--thread-working-bg', 'var(--color-' + bg + ')');
  }
  update();
  const observer = new MutationObserver(update);
  observer.observe(root, { attributes: true, attributeFilter: ['data-look', 'data-mode', 'data-theme', 'data-accent'] });
  observer.observe(document.head, { childList: true, subtree: true, characterData: true });
  return () => observer.disconnect();
}

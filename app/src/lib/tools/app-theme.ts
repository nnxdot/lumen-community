// Only resolved presentation values cross the frame boundary. No theme file, local paths,
// font data, remote resources, personal settings or executable CSS.
const pairs = {
  'background-primary': 'g', 'background-secondary': 's1', 'background-tertiary': 's2',
  'background-inverse': 'acc', 'background-ghost': 'hov', 'background-disabled': 's1',
  'background-info': 'acc-pale', 'background-danger': 'redbg',
  'background-success': 'greenbg', 'background-warning': 'amberbg',
  'text-primary': 'tx', 'text-secondary': 'm1', 'text-tertiary': 'm2',
  'text-inverse': 'acc-on', 'text-ghost': 'm1', 'text-disabled': 'm1',
  'text-info': 'acc-tx', 'text-danger': 'red', 'text-success': 'green', 'text-warning': 'amber',
  'border-primary': 'line', 'border-secondary': 'rule', 'border-tertiary': 'rule',
  'border-info': 'acc-ring', 'border-danger': 'redline', 'border-success': 'greenline',
  'border-warning': 'amberline', 'ring-primary': 'acc-tx', 'ring-secondary': 'tx',
  'ring-info': 'acc-tx', 'ring-danger': 'red', 'ring-warning': 'amber', 'ring-success': 'green',
};
const radii = { xs: '3', sm: '6', md: '8', lg: '12', xl: '16', full: 'pill' };

export function appVariables(read: (name: string) => string) {
  const out: Record<string, string> = {};
  function add(name: string, value: string) {
    const v = value.trim();
    if (v && v.length <= 512 && !/[;{}<>\\]|(?:url|var|image-set)\s*\(/i.test(v)) out[name] = v;
  }
  for (const [key, token] of Object.entries(pairs)) add('--color-' + key, read('--color-' + token));
  for (const [key, token] of Object.entries(radii)) add('--border-radius-' + key, read('--radius-' + token));
  add('--font-sans', read('--font-body') || read('--font-sans'));
  add('--font-mono', read('--font-mono'));
  return out;
}

export function currentVariables() {
  const style = getComputedStyle(document.documentElement);
  return appVariables(name => style.getPropertyValue(name));
}

// Replacing a saved theme or installing/rolling back a live patch can change the palette without
// changing its ID or light/dark mode. Coalesce the mutations and keep the current iframe mounted.
export function followAppTheme(update: () => void) {
  let next = 0;
  const observer = new MutationObserver(() => {
    if (!next) next = requestAnimationFrame(() => { next = 0; update(); });
  });
  observer.observe(document.documentElement, { attributes: true, attributeFilter: [
    'data-mode', 'data-theme', 'data-accent', 'data-accent-chosen', 'data-look', 'data-look-density',
    'data-look-square', 'data-effects', 'data-look-motion', 'style',
  ] });
  observer.observe(document.head, { childList: true, subtree: true, characterData: true });
  return () => { observer.disconnect(); cancelAnimationFrame(next); };
}

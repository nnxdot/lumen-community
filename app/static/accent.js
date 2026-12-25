// The person's accent colour (polish 12), set before the first paint so nothing flashes. The app keeps it here and,
// on a computer, in the shell's own settings too (src/lib/accent.ts). Teal needs no attribute.
try {
  var a = localStorage.getItem('lumen.accent');
  if (localStorage.getItem('lumen.accentChosen') === '1') document.documentElement.setAttribute('data-accent-chosen', '');
  if (a === 'blue' || a === 'plum' || a === 'orange' || a === 'ink') document.documentElement.setAttribute('data-accent', a);
} catch (e) {}
// The working effects (polish 79, src/lib/effects.svelte.ts) in force: Calm unless chosen, Off under reduced motion.
try {
  var e = localStorage.getItem('lumen.effects');
  document.documentElement.setAttribute('data-effects', matchMedia('(prefers-reduced-motion: reduce)').matches ? 'off' : e == 'off' || e == 'full' ? e : 'calm');
} catch (x) {
  document.documentElement.setAttribute('data-effects', 'calm');
}
// How a working thread shows in the lists (round 25, src/lib/work-mark.svelte.ts): the glow round its picture unless
// the line under the row is chosen.
try {
  document.documentElement.setAttribute('data-work-mark', localStorage.getItem('lumen.workMark') === 'line' ? 'line' : 'glow');
} catch (w) {
  document.documentElement.setAttribute('data-work-mark', 'glow');
}
// The theme (polish 26, src/lib/theme.ts): dark on the root before the first paint, so no light frame shows.
try {
  var t = localStorage.getItem('lumen.theme');
  if (t === 'dark' || (t === 'system' && matchMedia('(prefers-color-scheme: dark)').matches)) document.documentElement.setAttribute('data-theme', 'dark');
} catch (y) {}
// The conversation's text (round 9, src/lib/screens/settings/prefs-r9.ts): on the root before
// the first paint, so a thread never shows at the wrong size first.
try {
  var x = JSON.parse(localStorage.getItem('lumen.text') || '{}'), r = document.documentElement;
  if (x.size === 's' || x.size === 'l' || x.size === 'xl') r.setAttribute('data-tsize', x.size);
  if (x.code === 's' || x.code === 'l' || x.code === 'xl') r.setAttribute('data-csize', x.code);
  if (x.face === 'mono' || x.face === 'serif') r.setAttribute('data-tface', x.face);
  if (x.lig === true) r.setAttribute('data-lig', 'on');
} catch (z) {}
// The window's material behind the list (round 12, src/lib/window/material.svelte.ts): as the shell last said, never in
// a window of its own; the shell's answer at start corrects it.
try {
  if (localStorage.getItem('lumen.material') === 'on' && !/[?&]window=/.test(location.search)
    && !matchMedia('(prefers-reduced-transparency: reduce), (forced-colors: active), (prefers-contrast: more)').matches) {
    document.documentElement.setAttribute('data-material', 'on');
    if (localStorage.getItem('lumen.materialScope') === 'sidebar') document.documentElement.setAttribute('data-material-sidebar', '');
    var fill = Number(localStorage.getItem('lumen.materialStrength') ?? 50);
    if (isFinite(fill)) document.documentElement.style.setProperty('--material-strength', String(Math.max(0, Math.min(100, fill)) / 100));
  }
} catch (m) {}
// The theme (THEMES.md, src/lib/theme/look.ts): the look last shown here, as it was put on the page then (its
// attributes and its one stylesheet), so a theme other than Next shows from the first frame. Not with ?safe=1.
try {
  var L = JSON.parse(localStorage.getItem('lumen.look') || 'null'), R = document.documentElement;
  if (L && L.attrs && !/[?&]safe=1/.test(location.search)) {
    for (var k in L.attrs) if (/^[a-z-]+$/.test(k)) R.setAttribute(k === 'look' ? 'data-look' : k === 'square' ? 'data-look-square' : 'data-look-' + k, String(L.attrs[k]));
    if (L.css) {
      var S = document.createElement('style');
      S.id = 'lumen-look';
      S.textContent = String(L.css);
      document.head.appendChild(S);
    }
  }
} catch (l) {}
try {
  document.documentElement.setAttribute('data-mode', document.documentElement.getAttribute('data-theme') === 'dark' ? 'dark' : 'light');
} catch (d) {}
// Round 23 (lane nightstart, src/lib/theme/ground.ts): the ground of the look last shown, in the mode now in force, on
// the root before any stylesheet has loaded (the page's own CSS comes with its script), so the first frame is that
// ground and never white in dark; Next's own grounds where none is kept (builtin/lumen.json `g`). Not under the
// window's material (the material shows through) nor in a safe start. src/lib/theme.ts takes it off once the
// stylesheets draw the same ground.
try {
  var D = document.documentElement, G = null, dk = D.getAttribute('data-theme') === 'dark';
  try {
    G = JSON.parse(localStorage.getItem('lumen.ground') || 'null');
  } catch (g) {}
  if (/[?&]safe=1/.test(location.search)) G = null;
  var gc = G && typeof G[dk ? 'dark' : 'light'] === 'string' && /^#[0-9a-fA-F]{6}$/.test(G[dk ? 'dark' : 'light']) ? G[dk ? 'dark' : 'light'] : dk ? '#1e1d1b' : '#fbfaf7';
  D.style.colorScheme = dk ? 'dark' : 'light';
  if (D.getAttribute('data-material') !== 'on') D.style.backgroundColor = gc;
} catch (b) {}

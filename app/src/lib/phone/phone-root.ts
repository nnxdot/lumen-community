// What the phone's and the Fold's roots share: the history kept in step with pages and sheets (Android's Back), the
// keyboard lifting the composer, and the page's layout name on <body> for what Bits UI portals there.
import type { App } from '../state/app.svelte';
import { effects } from '../effects.svelte';
import { keepHistory } from './gesture';
import { installPosture } from './posture.svelte';
import { dissolveIn } from '../phosphor/look.svelte';

export function installPhone(app: App, root: () => HTMLElement | undefined) {
  const h = keepHistory(
    () => app.depth,
    () => app.back(),
  );
  // The keyboard: with interactive-widget=resizes-content the page itself shrinks; where it does not, the composer
  // is lifted by what the keyboard covers. Written only when the keyboard moves, never per frame.
  // Whether the keyboard is open, said on the root as data-kb: the page shrank by more than a keyboard's least
  // height (150 px) from the tallest it has been at this width (the app's shell resizes the page for the keyboard), or
  // the visual viewport says something covers it. The composer then sits on the keyboard, on the page's own ground,
  // with nothing of the thread showing between them.
  const vv = window.visualViewport;
  const tallest = new Map<number, number>();
  let previousHeight = vv?.height ?? innerHeight;
  let previousWidth = innerWidth;
  const onVV = () => {
    const el = root();
    if (!el) return;
    const kb = vv ? Math.max(0, Math.round(window.innerHeight - vv.height - vv.offsetTop)) : 0;
    el.style.setProperty('--kb', `${kb}px`);
    // Portals live outside the phone root. Use the visible bounds, including viewport panning.
    const css = document.documentElement.style;
    css.setProperty('--phone-top', (vv?.offsetTop ?? 0) + 'px');
    css.setProperty('--phone-height', (vv?.height ?? window.innerHeight) + 'px');
    const w = window.innerWidth;
    // Animated insets are already tracked by --kb. Smooth a single abrupt keyboard
    // resize without touching the scroll position or introducing a second inset.
    const height = vv?.height ?? innerHeight;
    const dy = previousHeight - height;
    const jump = previousWidth === w && Math.abs(dy) > 150;
    previousHeight = height;
    previousWidth = w;
    const top = Math.max(tallest.get(w) ?? 0, window.innerHeight);
    tallest.set(w, top);
    const open = kb > 0 || window.innerHeight < top - 150;
    if ((el.dataset.kb === 'open') !== open) {
      el.dataset.kb = open ? 'open' : '';
      if (jump && effects.moves && document.documentElement.dataset.lookMotion !== 'dissolve') {
        const parts = el.querySelectorAll<HTMLElement>('.pcomp,.pconv .conv');
        for (const part of parts) {
          if (part.classList.contains('conv') && part.scrollHeight - part.scrollTop - part.clientHeight > 64) continue;
          for (const a of part.getAnimations()) if (a.id === 'keyboard39') a.cancel();
          part.animate([{translate:'0 '+Math.sign(dy)*12+'px'}, {translate:'0 0'}], {id:'keyboard39',duration:180,easing:'ease-out'});
        }
      }
      // The keyboard put away (Back) leaves the field focused on Android, and its caret blinking keeps the web view
      // drawing twice a second: the field lets go of the focus, so nothing draws while nothing happens.
      const f = document.activeElement;
      if (!open && f instanceof HTMLElement && f.matches('textarea, input') && el.contains(f)) f.blur();
    }
  };
  onVV();
  vv?.addEventListener('resize', onVV);
  vv?.addEventListener('scroll', onVV);
  window.addEventListener('resize', onVV);
  // Round 13 (10): a foldable's fold and how it stands (book mode, tabletop).
  const offPosture = installPosture();
  return {
    sync: () => h.sync(),
    destroy() {
      offPosture();
      h.destroy();
      vv?.removeEventListener('resize', onVV);
      vv?.removeEventListener('scroll', onVV);
      document.documentElement.style.removeProperty('--phone-height');
      document.documentElement.style.removeProperty('--phone-top');
      window.removeEventListener('resize', onVV);
    },
  };
}

/** A page pushed or popped on a phone comes in with a 28 px slide and a fade, 240 ms; under reduced motion it does not. */
export function slideIn(node: HTMLElement, dir: number) {
  // Round 16 (lane phosphor): under the dissolve (data-look-motion) the page dissolves in where it is.
  if (!dir || dissolveIn(node) || matchMedia('(prefers-reduced-motion: reduce)').matches) return;
  node.animate([{ opacity: 0, transform: `translateX(${dir * 28}px)` }, { opacity: 1, transform: 'none' }], { duration: 240, easing: 'cubic-bezier(.23,1,.32,1)' });
}

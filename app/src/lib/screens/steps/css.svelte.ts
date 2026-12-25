// The helpers' stylesheet (steps.css), linked once when the first of its pieces is drawn: imported as a file of its
// own (?url), as the app's other late parts are (state/lazy.svelte.ts), since a component's own styles would be put
// on the first page. A piece draws nothing until it has loaded, so it is never seen without its styles.
import href from './steps.css?url';

export const stepsCss = $state({ ready: false });
let linked = false;

export function useStepsCss() {
  if (linked || typeof document === 'undefined') return;
  linked = true;
  const l = document.createElement('link');
  l.rel = 'stylesheet';
  l.href = href;
  l.onload = l.onerror = () => (stepsCss.ready = true);
  document.head.append(l);
}

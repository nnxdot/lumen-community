// PROJECTS.md: the Run key's and the home row's stylesheet, linked once when either first shows.
import href from './projects-keys.css?url';

let done = false;
export function keysCss() {
  if (done || typeof document === 'undefined') return;
  done = true;
  const l = document.createElement('link');
  l.rel = 'stylesheet';
  l.href = href;
  document.head.append(l);
}

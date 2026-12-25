import { effects } from '../../effects.svelte';

// Animate the existing scroll pane's contents only. Keeping a second copy of a
// settings form alive during an outro could duplicate listeners or apply stale input.
export function paneMotion(node: HTMLElement, position: number) {
  let animation: Animation | undefined;
  function play(direction: number) {
    animation?.cancel();
    const root = document.documentElement.dataset;
    if (!effects.moves || root.effects === 'off' || !node.animate || matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    const dissolve = root.lookMotion === 'dissolve';
    animation = node.animate([
      {opacity:0.58, transform:dissolve ? 'none' : 'translateY(' + direction * 9 + 'px)'},
      {opacity:1, transform:'none'},
    ], {duration:210, easing:dissolve ? 'steps(5)' : 'cubic-bezier(.22,.72,.24,1)'});
  }
  return {
    update(next: number) {
      if (position === next) return;
      play(Math.sign(next - position));
      position = next;
    },
    destroy() { animation?.cancel(); },
  };
}

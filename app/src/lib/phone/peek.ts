import type { App } from '../state/app.svelte';
import { effects } from '../effects.svelte';

// The first 28px are reserved by swipeReply. Leave vertical scrolling and text selection native.
export function peek(node: HTMLElement, app: App) {
  let x = 0, y = 0, dx = 0, pending = false;
  let layer: HTMLElement | undefined;
  let settling: Animation | undefined;
  function clear() {
    pending = false;
    layer?.remove();
    layer = undefined;
    node.style.removeProperty('translate');
    node.style.removeProperty('box-shadow');
  }
  function start(e: TouchEvent) {
    const t = e.touches[0];
    if (!t || t.clientX >= 28 || app.pstack.length !== 1 || app.nav !== 'inbox' ||
      app.settingsTab || app.sheet || app.newOpen || e.touches.length !== 1 ||
      (e.target as Element).closest('button,a,input,textarea,pre,canvas,[contenteditable]')) return;
    settling?.cancel();
    clear();
    pending = true;
    x=t.clientX;y=t.clientY;dx=0;
  }
  function move(e: TouchEvent) {
    if (!pending) return;
    const t=e.touches[0];
    if (!t || e.touches.length !== 1 || window.getSelection()?.isCollapsed===false) return clear();
    const delta=t.clientX-x;
    if (Math.abs(t.clientY-y)>Math.max(10,delta*.55) || delta < -4) return clear();
    if (delta < 9 && !layer) return;
    if (e.cancelable) e.preventDefault();
    dx=Math.max(0,delta);
    if (!effects.moves || document.documentElement.dataset.lookMotion==='dissolve') return;
    if (!layer) {
      layer=document.createElement('aside');
      layer.className='peek39'; layer.inert=true;
      const title=document.createElement('h2'); title.textContent=app.inboxScope; layer.append(title);
      for (const id of app.listOrder().slice(0,12)) {
        const row=document.createElement('div');row.className='ell bidi';
        row.textContent=app.shells.get(id)?.title || 'Untitled';layer.append(row);
      }
      node.before(layer);
    }
    node.style.translate=dx+'px';
    node.style.boxShadow='0 0 18px var(--color-rule)';
  }
  function end() {
    if (!pending) return;
    if (dx>=Math.min(135,node.clientWidth*.34)) {clear();app.back();return;}
    if (layer && effects.moves) {
      settling=node.animate([{translate:dx+'px'},{translate:'0px'}],{duration:180,easing:'ease-out'});
      settling.onfinish=clear;
      pending=false;
    } else clear();
  }
  node.addEventListener('touchstart',start,{passive:true});
  node.addEventListener('touchmove',move,{passive:false});
  node.addEventListener('touchend',end);
  node.addEventListener('touchcancel',clear);
  return {destroy(){settling?.cancel();clear();node.removeEventListener('touchstart',start);
    node.removeEventListener('touchmove',move);node.removeEventListener('touchend',end);node.removeEventListener('touchcancel',clear);}};
}

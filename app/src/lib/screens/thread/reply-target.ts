import type { App } from '../../state/app.svelte';
import { quoteOf, splitReply, type InlineReply } from '../../state/inline-reply';
import { replyText } from '../steps/reply-text';
import { mediaExcerpt, mediaSelector } from './reply-media';
import { effects } from '../../effects.svelte';
import { waitingRequest } from './answer-box';

export function replyTarget(app: App, target: Element, selection = '', whole = false): InlineReply | undefined {
  const row = target.closest<HTMLElement>('[data-cx^="m:"]');
  const view = app.detail;
  if (!row || !view || app.guest || !row.closest('.conv')) return;
  const helper = target.closest<HTMLElement>('[data-helper-result]');
  const id = row.dataset.cx!.slice(2);
  const entry = view.entries.find(e => e.id === id);
  if (!helper && entry?.type !== 'agent' && entry?.type !== 'user') return;
  const author = helper?.querySelector('.who b')?.textContent ||
    (entry?.type === 'agent' ? app.agentName(entry.agentId) : 'You');
  const source = helper?.dataset.helperResult ?? id;
  if (selection) return quoteOf(source, author, selection);
  const media = target.closest<HTMLElement>(mediaSelector);
  const ref = media && mediaExcerpt(media);
  if (ref) return quoteOf(source, author, ref);
  const block = !whole && target.closest('pre, .md p, .md li, .md blockquote, .md h1, .md h2, .md h3');
  if (block && block.textContent?.trim()) return quoteOf(source, author, block.textContent);
  if (helper) return quoteOf(source, author, helper.dataset.replyBody || '');
  if (entry?.type === 'agent') return quoteOf(id, author, replyText(entry.text, entry.state === 'working'));
  if (entry?.type === 'user') return quoteOf(id, author, splitReply(entry.text).text || entry.attachments?.map(a => a.name).join(', ') || '');
}

export function beginReply(app: App, thread: string, reply?: InlineReply) {
  const view = app.detail;
  if (view?.id !== thread || app.guest) return;
  if (!reply) return app.say('Select some text to reply to.');
  if (waitingRequest(app, thread) || view.pending.some(p => p.type === 'question' && p.allowText)) {
    return app.say('Answer the pending question first.');
  }
  view.composer.setReply(reply);
  app.focusComposer++;
}

// One listener set per transcript. Leave edge navigation, vertical scrolling,
// long presses, text selection and horizontally scrolling code to the host.
export function swipeReply(node: HTMLElement, app: App) {
  let drag: { x: number; y: number; target: Element; part: HTMLElement; id: string; dx: number; at: number } | undefined;
  let badge: HTMLElement | undefined;
  let anim: Animation | undefined;
  function cancel() {
    badge?.remove();
    badge = undefined;
    drag = undefined;
    anim?.cancel();
    anim = undefined;
  }
  function start(e: TouchEvent) {
    cancel();
    const t = e.target, f = e.touches[0];
    if (!app.detail || app.guest || e.touches.length !== 1 || f.clientX < 28 || !(t instanceof Element)
      || t.closest('a:not([data-path]),input,textarea,select,table,video,canvas,[data-selecting],.inline-quote')
      || (t.closest('button') && !t.closest('.report-toggle,[data-attachment],.rpic'))
      || window.getSelection()?.isCollapsed === false) return;
    const part = t.closest<HTMLElement>(mediaSelector + ', .helper-report, .md p, .md li, pre, .bub, .agw');
    if (!part || !t.closest('[data-cx^="m:"]') || part.scrollWidth > part.clientWidth + 2) return;
    drag = { x:f.clientX, y:f.clientY, target:t, part, id:app.detail.id, dx:0, at:e.timeStamp };
  }
  function move(e: TouchEvent) {
    const d = drag;
    if (!d) return;
    if (e.touches.length !== 1 || !d.part.isConnected) return cancel();
    const dx = e.touches[0].clientX - d.x, dy = Math.abs(e.touches[0].clientY - d.y);
    if (dx < -8 || dy > Math.max(9, dx * .55) || (!d.dx && e.timeStamp - d.at > 360)) return cancel();
    d.dx = dx;
    if (dx < 10) { anim?.cancel(); badge?.remove(); badge = undefined; return; }
    if (!badge) {
      badge = document.createElement('span');
      badge.className = 'quote39';
      badge.textContent = 'Quote';
      badge.setAttribute('aria-hidden','true');
      badge.style.top = d.y - 16 + 'px';
      badge.style.left = node.getBoundingClientRect().left + 4 + 'px';
      document.body.append(badge);
    }
    badge.dataset.ready = String(dx >= 52);
    if (e.cancelable) e.preventDefault();
    if (!effects.moves || !d.part.animate) return;
    anim?.cancel();
    anim = d.part.animate([{ translate: Math.min(26, dx * .35) + 'px', backgroundColor: dx >= 52 ?
      'color-mix(in srgb, var(--color-acc) 16%, transparent)' : 'transparent' }], {duration:1,fill:'forwards'});
    anim.finish();
  }
  function end(e: TouchEvent) {
    const d = drag;
    cancel();
    if (!d || !d.part.isConnected || d.dx < 52 || e.changedTouches[0].clientX - d.x < 52) return;
    if (e.cancelable) e.preventDefault();
    beginReply(app, d.id, replyTarget(app, d.target));
    if (effects.moves) d.part.animate?.([{translate:'18px'}, {translate:'0px'}], {duration:170,easing:'ease-out'});
  }
  node.addEventListener('touchstart', start, {passive:true});
  node.addEventListener('touchmove', move, {passive:false});
  node.addEventListener('touchend', end);
  node.addEventListener('touchcancel', cancel);
  return { destroy() {
    cancel();
    node.removeEventListener('touchstart', start);
    node.removeEventListener('touchmove', move);
    node.removeEventListener('touchend', end);
    node.removeEventListener('touchcancel', cancel);
  }};
}

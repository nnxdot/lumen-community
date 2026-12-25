import type { App } from '../../state/app.svelte';
import { pathFound } from './path-links.svelte';

// Only resolved, in-project text. Clicking still uses the normal Files command.
export function installPeek(app: App) {
  let link: HTMLElement | null = null, tip: HTMLElement | undefined;
  let timer: ReturnType<typeof setTimeout>;
  function clear() {clearTimeout(timer);link=null;tip?.remove();tip=undefined;}
  async function read(a: HTMLElement) {
    const {tid,path,line} = a.dataset;
    if (!tid || !path || document.documentElement.dataset.hide) return;
    const file = pathFound(tid,path);
    if (!file?.text || !file.rel || file.kind !== 'file') return;
    try {
      const r = await app.engine.call('files.read',{threadId:tid,path:file.rel});
      if (link !== a || !a.isConnected || r.kind !== 'text' || !r.text || document.documentElement.dataset.hide) return;
      const n=Math.max(1,Number(line)||1), first=Math.max(0,n-3);
      const box=document.createElement('pre');
      box.className='ref39';box.role='tooltip';
      box.textContent=file.rel+'\n'+r.text.split('\n',first+6).slice(first).map((s,i)=>
        (first+i+1===n?'› ':'  ')+(first+i+1)+'  '+s.slice(0,160)).join('\n');
      const pos=a.getBoundingClientRect();
      document.body.append(box);tip=box;
      box.style.left=Math.max(8,Math.min(pos.left,innerWidth-box.offsetWidth-8))+'px';
      box.style.top=Math.max(8,pos.bottom+box.offsetHeight+12 < innerHeight?pos.bottom+6:pos.top-box.offsetHeight-6)+'px';
    } catch { /* File changed, offline, or protected. Keep the link. */ }
  }
  function over(e:Event) {
    if (e instanceof PointerEvent && e.pointerType !== 'mouse') return;
    const a = (e.target as Element)?.closest?.<HTMLElement>('a.plink[data-path]');
    if (a===link) return;
    clear();
    if(a){link=a;timer=setTimeout(()=>void read(a),350);}
  }
  const abort = new AbortController();
  const opts = {capture:true,signal:abort.signal};
  for (const name of ['pointerover','focusin']) document.addEventListener(name,over,opts);
  for (const name of ['pointerdown','keydown','scroll','focusout','pointercancel','lumen-hide']) document.addEventListener(name,clear,opts);
  return ()=>{abort.abort();clear();};
}

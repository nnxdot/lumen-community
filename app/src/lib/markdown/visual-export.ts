import { saveBlob } from '../media/actions';
import type { Grid } from './inspect';

// Quote all fields, including embedded newlines. Escape spreadsheet commands,
// preserving genuine signed numbers as numbers.
export function csv(grid:Grid) {
  return [grid.head,...grid.rows].map(r=>r.map(v=>{
    const text=/^\s*[=+@-]/.test(v)&&!/^[-+]?\d+(\.\d+)?$/.test(v)?"'"+v:v;
    return '"'+text.replaceAll('"','""')+'"';
  }).join(',')).join('\r\n');
}

// Rebuild the drawing from geometry and plain text. Never serialize arbitrary
// DOM, images, links, stylesheets, event handlers or sandboxed app contents.
function vector(card:HTMLElement,title:string) {
  const source=card.querySelector<SVGSVGElement>('.vch-plot > svg,.rv-pie > svg,.vdg-in > svg');
  const rows=Array.from(card.querySelectorAll<HTMLElement>('.vch-row,.iv-lane'));
  const tiles=card.querySelector<HTMLElement>('.iv-map');
  const flow=card.querySelector<SVGSVGElement>('.iv-flow>svg');
  if(!source&&!rows.length&&!tiles&&!flow)throw Error('No plot');
  const ns='http://www.w3.org/2000/svg';
  const svg=document.createElementNS(ns,'svg');
  const w=source?.viewBox.baseVal.width??720;
  const h=source?.viewBox.baseVal.height??(tiles?440:flow?flow.viewBox.baseVal.height:rows.length*45);
  const width=Math.max(340,w+32);
  const labels=Array.from(card.querySelectorAll<HTMLElement>('.rv-leg>span,.vc-leg>span'));
  const height=h+80+labels.length*22;
  if(width>16384||height>16384||width*height>16000000)throw Error('Too large');
  const box=(tag:string,attrs:Record<string,string|number>,parent:SVGElement=svg)=>{
    const el=document.createElementNS(ns,tag);
    for(const [k,v] of Object.entries(attrs))el.setAttribute(k,String(v));
    parent.append(el);return el;
  };
  svg.setAttribute('viewBox','0 0 '+width+' '+height);
  svg.setAttribute('width',String(width));svg.setAttribute('height',String(height));
  const style=getComputedStyle(card);
  box('rect',{width,height,fill:style.backgroundColor});
  const text=(s:string,x:number,y:number,size=13,parent:SVGElement=svg,anchor='start')=>{
    const t=box('text',{x,y,'font-size':size,'font-family':'sans-serif','text-anchor':anchor,fill:style.color},parent);
    t.textContent=s;
    return t;
  };
  const sim=card.querySelector('.iv-cut')&&card.querySelector('.iv-detail')?.textContent?.includes('Simulation');
  text((sim?'Simulation · ':'')+title,14,23,15);
  const g=box('g',{transform:'translate('+(width-w)/2+',38)'});
  const short=(s:string,count:number)=>s.length>count?s.slice(0,count-1)+'…':s;
  // Horizontal bars and build lanes share the same start and width scales.
  rows.forEach((row,i)=>{
    const y=i*45, bar=row.querySelector('i')!;
    text(short(row.firstElementChild?.textContent??'',65),0,y+14,13,g);
    text(row.querySelector('.vch-row-value')?.textContent??row.lastElementChild?.textContent??'',w,y+14,13,g,'end');
    const x=(parseFloat(bar.style.marginLeft)||0)*w/100;
    box('rect',{x,y:y+21,width:(parseFloat(bar.style.width)||0)*w/100,height:12,rx:4,fill:getComputedStyle(bar).backgroundColor},g);
  });
  for(const t of tiles?.querySelectorAll<HTMLElement>('button,i')??[]){
    const x=parseFloat(t.style.left)*w/tiles!.clientWidth,y=parseFloat(t.style.top)*h/tiles!.clientHeight;
    const tw=parseFloat(t.style.width)*w/tiles!.clientWidth,th=parseFloat(t.style.height)*h/tiles!.clientHeight;
    box('rect',{x,y,width:Math.max(0,tw-2),height:Math.max(0,th-2),rx:8,fill:getComputedStyle(t).backgroundColor},g);
    if(tw>44&&th>22){
      text(short(t.querySelector('b')?.textContent??t.getAttribute('aria-label')??'',Math.floor(tw/9)),x+tw/2,y+th/2,12,g,'middle');
      if(th>42)text(t.querySelector('span')?.textContent??'',x+tw/2,y+th/2+16,11,g,'middle');
    }
  }
  if(flow){
    for(const p of flow.querySelectorAll('path')){
      const cs=getComputedStyle(p);
      box('path',{d:p.getAttribute('d')!,fill:cs.fill,opacity:cs.opacity,transform:'translate(180,0) scale(3.6,1)'},g);
    }
    card.querySelectorAll('.iv-nodes').forEach((col,i)=>{
      const items=col.querySelectorAll('button');
      items.forEach((b,j)=>{
        const x=i?w:0,y=h*(j+.5)/items.length,anchor=i?'end':'start';
        text(short(b.querySelector('b')?.textContent??'',22),x,y-2,13,g,anchor);
        text(b.querySelector('span')?.textContent??'',x,y+14,12,g,anchor);
      });
    });
  }
  for(const n of source?.querySelectorAll('path,rect,circle,line,text')??[]){
    const el=box(n.localName,{},g),cs=getComputedStyle(n);
    for(const k of ['d','x','y','cx','cy','rx','ry','x1','x2','y1','y2','r','width','height','text-anchor','fill-rule']){
      const v=n.getAttribute(k);
      if(v)el.setAttribute(k,v);
    }
    for(const k of ['fill','stroke','stroke-width','stroke-dasharray','stroke-linecap','opacity','font-size','font-weight']){
      const v=cs.getPropertyValue(k);
      if(v&&!v.includes('url('))el.setAttribute(k,v);
    }
    if(n.closest('.vc-dim'))el.setAttribute('opacity','0.2');
    if(n.localName==='text'){el.textContent=n.textContent;el.setAttribute('font-family','sans-serif');}
  }
  for(const n of card.querySelectorAll<HTMLElement>('.vch-lab')){
    text(n.textContent??'',parseFloat(n.style.left)+n.offsetWidth/2,h-9,11,g,'middle');
  }
  for(const n of card.querySelectorAll<HTMLElement>('.vdg-nd,.vdg-el')){
    const x=parseFloat(n.style.left),y=parseFloat(n.style.top),cs=getComputedStyle(n);
    const node=n.classList.contains('vdg-nd');
    box('rect',{x:node?x:x-n.offsetWidth/2,y:node?y:y-n.offsetHeight/2,width:n.offsetWidth,height:n.offsetHeight,rx:8,fill:cs.backgroundColor},g);
    const lines=Array.from(n.querySelectorAll('.vdg-t,.vdg-ls span'),x=>x.textContent??'');
    if(!lines.length)lines.push(n.textContent??'');
    lines.forEach((s,i)=>text(s,node?x+n.offsetWidth/2:x,(node?y+n.offsetHeight/2:y)+4+(i-(lines.length-1)/2)*15,12,g,'middle').setAttribute('fill',cs.color));
  }
  labels.forEach((n,i)=>{
    const dot=n.querySelector('i');
    if(dot)box('circle',{cx:18,cy:h+63+i*22,r:5,fill:getComputedStyle(dot).backgroundColor});
    text(n.innerText.replace(/\s+/g,' '),32,h+68+i*22);
  });
  return {svg:new XMLSerializer().serializeToString(svg),width,height};
}
export async function exportCard(app:Parameters<typeof saveBlob>[0],card:HTMLElement,title:string,format:'csv'|'png'|'svg',grid?:Grid){
  const file=title.replace(/[^\p{L}\p{N}_ -]/gu,'').trim().slice(0,80)||'Lumen';
  if(format==='csv'&&grid)return saveBlob(app,file+'.csv',new Blob(['\uFEFF',csv(grid)],{type:'text/csv'}));
  const {svg,width,height}=vector(card,title);
  const blob=new Blob([svg],{type:'image/svg+xml'});
  if(format==='svg')return saveBlob(app,file+'.svg',blob);
  const image=new Image(),url=URL.createObjectURL(blob);
  try{
    image.src=url;
    await image.decode();
    const canvas=document.createElement('canvas');
    const scale=Math.min(2,Math.sqrt(16000000/(width*height)),16384/Math.max(width,height));
    canvas.width=width*scale;canvas.height=height*scale;
    canvas.getContext('2d')!.drawImage(image,0,0,canvas.width,canvas.height);
    const png=await new Promise<Blob|null>(resolve=>canvas.toBlob(resolve));
    if(!png)throw Error('No image');
    return saveBlob(app,file+'.png',png);
  }finally{URL.revokeObjectURL(url);}
}

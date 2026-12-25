import { calculate, type Interactive, type Lane } from './interactive';
import { fmt, type Point } from './visual';

export type Grid = { head:string[]; rows:string[][] };
export const percent=(n:number,d:number)=>d ? fmt(n/d*100,1)+'%' : '—';

// Largest remainders distribute rounding error, including equal shares.
export function shares(values:number[]) {
  const peak=Math.max(...values);
  const sum=values.reduce((t,v)=>t+v/peak,0);
  const exact=values.map(v=>v/peak/sum*1000);
  const units=exact.map(Math.floor);
  const order=exact.map((n,i)=>({i,f:n-units[i]})).sort((a,b)=>b.f-a.f);
  for(let i=0,left=1000-units.reduce((a,b)=>a+b,0);i<left;i++)units[order[i].i]++;
  return units.map(n=>n/10);
}

export function numberCell(s:string) {
  const match=/^([$€£]?)([+\-−]?(?:\d{1,3}(?:,\d{3})+|\d+)(?:\.\d+)?)(%|ms|s|m|h)?$/.exec(s.trim());
  if(!match)return;
  const value=Number(match[2].replaceAll(',','').replace('−','-'));
  if(Number.isFinite(value))return {value,unit:match[1]+(match[3]??'')};
}
export function ordered(grid:Grid,col:number,dir:number,changes=false):Grid {
  let {head,rows}=grid;
  if(changes&&head.length===3&&rows.length&&rows.every(r=>r.length===3)){
    const pairs=rows.map(r=>[numberCell(r[1]),numberCell(r[2])]);
    if(pairs.every(([a,b])=>a&&b&&a.unit===b.unit)){
      head=[...head,'Change'];
      rows=rows.map((r,i)=>{
        const [a,b]=pairs[i],delta=b!.value-a!.value,u=a!.unit;
        return [...r,(/[$€£]/.test(u)?u:'')+(delta>0?'+':'')+fmt(delta,6)+(/[$€£]/.test(u)?'':u)];
      });
    }
  }
  if(col<0)return {head,rows};
  const collator=new Intl.Collator(undefined,{numeric:true});
  const sorted=rows.map(r=>({r,s:r[col]??'',n:numberCell(r[col]??'')}));
  sorted.sort((a,b)=>dir*(a.n&&b.n?a.n.unit.localeCompare(b.n.unit)||a.n.value-b.n.value:
    a.n?-1:b.n?1:collator.compare(a.s,b.s)));
  return {head,rows:sorted.map(x=>x.r)};
}

export function metric(p:Point){
  const previous=p.previous;
  const delta=previous!==undefined?p.value-previous:undefined;
  const label=delta===undefined?p.delta:(delta>0?'+':'')+fmt(delta);
  const sign=delta===undefined?Math.sign(Number(label?.replace('−','-').match(/^[+-]?\d+(?:\.\d+)?/)?.[0])):Math.sign(delta);
  return {label,tone:!sign||!p.better?0:p.better==='lower'?-sign:sign};
}

export function trace(id:string,edges:{from:string;to:string}[],down:boolean) {
  const seen=new Set([id]);
  const next=new Map<string,string[]>();
  for(const e of edges){
    const [a,b]=down?[e.from,e.to]:[e.to,e.from];
    if(!next.has(a))next.set(a,[]);
    next.get(a)!.push(b);
  }
  for(const k of seen)for(const child of next.get(k)??[])seen.add(child);
  return seen;
}

// Only explicit edges can move downstream work. Preserve any idle gap.
export function schedule(lanes:Lane[],serial:boolean,index:number,cut:number) {
  const out:(Lane & {end:number})[]=[];
  for(const [i,l] of lanes.entries()){
    const duration=l.duration-(i===index?cut:0);
    const deps=l.depends??[];
    const gap=deps.length?l.start-Math.max(...deps.map(j=>lanes[j].start+lanes[j].duration)):0;
    const start=serial?(out.at(-1)?.end??0):deps.length?Math.max(...deps.map(j=>out[j].end))+gap:l.start;
    out.push({...l,start,duration,end:start+duration});
  }
  return out;
}

// A general arithmetic expression need not be monotonic. Search a bounded
// discrete range from the top, never treating undefined results as affordable.
export function affordable(data:Interactive,values:(string|number|boolean)[],index:number){
  if(data.kind!=='calculator'||data.budget===undefined)return;
  const field=data.fields[index],map=new Map(data.fields.map((f,i)=>[f.id,Number(values[i])]));
  let k=Math.floor((field.max-field.min)/field.step+1e-8);
  if(k>10000)return;
  for(;k>=0;k--){
    const n=Number((field.min+k*field.step).toPrecision(15));
    map.set(field.id,n);
    const result=calculate(data.formula,map);
    if(result!==null && result<=data.budget+Number.EPSILON*Math.abs(data.budget)*4)return n;
  }
}

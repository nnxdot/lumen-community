import type { Shared } from '../business/model';

export function mentions(text:string, people:Shared['people'], preferred=''){
  const sorted=people.slice().sort((a,b)=>b.label.length-a.label.length || Number(b.id===preferred)-Number(a.id===preferred));
  const parts:{text:string;id?:string}[]=[];
  let start=0;
  for(let i=text.indexOf('@');i!==-1;i=text.indexOf('@',i+1)){
    if(i && /[\p{L}\p{N}_.+@-]/u.test(text[i-1]))continue;
    const p=sorted.find(p=>p.label && text.startsWith(p.label,i+1) && !/[\p{L}\p{N}_-]/u.test(text[i+1+p.label.length]??''));
    if(!p)continue;
    if(start<i)parts.push({text:text.slice(start,i)});
    start=i+1+p.label.length;
    parts.push({text:text.slice(i,start),id:p.id});
    i=start-1;
  }
  if(start<text.length)parts.push({text:text.slice(start)});
  return parts;
}

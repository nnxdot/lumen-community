// Interactive reply cards are data only. No expressions reach a JS or CSS interpreter.
import { fileVisualKind } from './visual-file';

export const interactiveKinds = ['controls','calculator','before-after','build-lanes','cost-flow','file-map'];
type Field = {
  id: string; label: string; type: 'range'|'select'|'toggle'|'color'|'text';
  value: number|string|boolean; min: number; max: number; step: number; options: string[]; unit: string;
};
export type Lane = { depends?:number[]; label:string; start:number; duration:number; detail:string };
export type Link = { from:string; to:string; value:number };
export type Tile = { label:string; file?:string; value:number; added?:number; removed?:number; detail:string };
export type Interactive =
  | { kind:'controls'|'calculator'; fields:Field[]; formula:string; template:string; images:string[]; budget?:number; precision:number }
  | { kind:'before-after'; before:string; after:string; left:string; right:string }
  | { kind:'build-lanes'; lanes:Lane[] }
  | { kind:'cost-flow'; links:Link[] }
  | { kind:'file-map'; tiles:Tile[] };

type Obj = Record<string,unknown>;
function check(condition: unknown): asserts condition {
  if (!condition) throw new Error('Invalid visual data');
}
function text(v:unknown, limit=160) {
  check(typeof v==='string' && v.trim().length && v.length<=limit);
  return v.trim();
}
function number(v:unknown, min=0) {
  check(typeof v==='number' && Number.isFinite(v) && v>=min && v<=1e15);
  return v;
}
function list(v:unknown, limit:number):unknown[] {
  check(Array.isArray(v) && v.length && v.length<=limit);
  return v;
}
function objects(v:unknown, limit:number) {
  return list(v,limit).map(x=>{
    check(x && typeof x==='object' && !Array.isArray(x));
    return x as Obj;
  });
}
function picture(v:unknown) {
  const path=text(v,2000);
  check(fileVisualKind({path})==='image');
  return path;
}
function field(x:Obj,i:number,calc:boolean):Field {
  const id=text(x.id??'x'+(i+1),40), label=text(x.label??id);
  check(/^[a-zA-Z_]\w*$/.test(id));
  const type=x.type??(x.options?'select':typeof x.value==='boolean'?'toggle':'range');
  check(typeof type==='string');
  check(!calc || type==='range');
  let value:Field['value'],min=0,max=100,step=1,options:string[]=[];
  switch(type) {
    case 'range':
      min=number(x.min??0,-1e15); max=number(x.max??100,-1e15); step=number(x.step??1);
      value=number(x.value??min,min);
      check(max>min && value<=max && step>0 && (max-min)/step<=1e9);
      check(Math.abs((value-min)/step-Math.round((value-min)/step))<1e-6);
      break;
    case 'toggle': check(typeof x.value==='boolean');value=x.value;break;
    case 'select':
      options=list(x.options,20).map(o=>text(o));
      value=text(x.value??options[0]);check(options.includes(value));break;
    case 'color': value=text(x.value);check(/^#[0-9a-f]{6}$/i.test(value));break;
    case 'text': value=text(x.value,300);break;
    default: throw new Error('Unsupported control');
  }
  return {id,label,type,value,min,max,step,options,unit:x.unit?text(x.unit,24):''};
}

// Recursive descent over a length-bounded arithmetic grammar. Unknown names, implicit
// multiplication, calls and trailing input are errors. A zero divisor is recoverable.
export function calculate(source:string, values:ReadonlyMap<string,number>):number|null {
  check(source.length<=256);
  const tokens=source.match(/[a-zA-Z_]\w*|(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?|[^\s]/g)??[];
  let i=0;
  function atom():number {
    const t=tokens[i++];
    if(t==='('){const n=expr();check(tokens[i++]===')');return n;}
    if(t==='-')return -atom();
    if(t==='+')return atom();
    if(values.has(t))return values.get(t)!;
    check(Number.isFinite(Number(t)));
    return Number(t);
  }
  function term(){
    let n=atom();
    while(tokens[i]==='*'||tokens[i]==='/'){
      const op=tokens[i++],b=atom();
      n=op==='*'?n*b:b===0?NaN:n/b;
    }
    return n;
  }
  function expr(){
    let n=term();
    while(tokens[i]==='+'||tokens[i]==='-')n+=tokens[i++]==='+'?term():-term();
    return n;
  }
  const result=expr();
  check(i===tokens.length);
  return Number.isFinite(result)?result:null;
}

export function readInteractive(kind:string,o:Obj,data:unknown[],file:(v:unknown)=>string|undefined):Interactive|undefined {
  try {
    switch(kind) {
      case 'controls':
      case 'calculator': {
        const fields=objects(o.controls??o.inputs??data,12).map((x,i)=>field(x,i,kind==='calculator'));
        const initial=new Map(fields.map(x=>[x.id,Number(x.value)]));
        check(initial.size===fields.length);
        const formula=kind==='calculator'?text(o.formula,256):'';
        if(formula)calculate(formula,initial);
        const template=o.template?text(o.template,500):'';
        const images=o.images?list(o.images,6).map(picture):o.image?[picture(o.image)]:[];
        const precision=number(o.precision??2);check(Number.isInteger(precision)&&precision<=8);
        return {kind,fields,template,images,formula,precision,budget:o.budget==null?undefined:number(o.budget)};
      }
      case 'before-after':
        return {kind,before:picture(o.before),after:picture(o.after),left:text(o.beforeLabel??'Before'),right:text(o.afterLabel??'After')};
      case 'build-lanes': {
        let cursor=0;
        const lanes:Lane[]=[];
        for(const x of objects(data,100)){
          const depends=x.dependsOn===undefined?[]:list(x.dependsOn,100).map(name=>{
            const matches=lanes.flatMap((l,i)=>l.label===name?[i]:[]);
            check(matches.length===1);
            return matches[0];
          });
          const ready=Math.max(0,...depends.map(i=>lanes[i].start+lanes[i].duration));
          const start=number(x.start??(depends.length?ready:cursor)),duration=number(x.duration??x.value);
          check(start>=ready);
          check(duration>0 && start+duration>start);
          cursor=start+duration;
          lanes.push({label:text(x.label),start,duration,depends,detail:x.detail?text(x.detail,500):''});
        }
        return {kind,lanes};
      }
      case 'cost-flow': {
        const links=objects(data,200).map(x=>({from:text(x.from??x.source),to:text(x.to??x.target),value:number(x.value)}));
        check(links.some(x=>x.value>0));
        return {kind,links};
      }
      case 'file-map': {
        const tiles=objects(data,500).map(x=>{
          const path=file(x.file??x.path);
          check((x.file==null && x.path==null)||path);
          const added=x.added==null?undefined:number(x.added),removed=x.removed==null?undefined:number(x.removed);
          const value=number(x.value??((added??0)+(removed??0)));
          return {label:text(x.label??path,1024),file:path,value,added,removed,detail:x.detail?text(x.detail,500):''};
        });
        check(tiles.some(x=>x.value>0));
        return {kind,tiles};
      }
    }
  } catch { return; }
}

// Allocate equal label rows but scale every ribbon by the same factor at both ends.
export function costFlow(links:Link[]) {
  function nodes(side:'from'|'to') {
    const totals=new Map<string,number>();
    for(const l of links)totals.set(l[side],(totals.get(l[side])??0)+l.value);
    return Array.from(totals,([name,value])=>({name,value,offset:0}));
  }
  const left=nodes('from'),right=nodes('to');
  const count=Math.max(left.length,right.length);
  const height=Math.max(190,56*count);
  // Normalize before multiplying so even very small decimal amounts stay finite.
  const peak=Math.max(...left.map(n=>n.value),...right.map(n=>n.value));
  const scale=Math.min(...[left,right].map(a=>(height/a.length-10)/(Math.max(...a.map(n=>n.value))/peak)));
  for(const a of [left,right])a.forEach((n,i)=>n.offset=(i+.5)*height/a.length-(n.value/peak)*scale/2);
  const bands=links.map(l=>{
    const i=left.findIndex(n=>n.name===l.from),j=right.findIndex(n=>n.name===l.to);
    const a=left[i],b=right[j],x=a.offset,y=b.offset,h=l.value/peak*scale;
    a.offset+=h;b.offset+=h;
    return {i,j,d:`M0 ${x} C42 ${x} 58 ${y} 100 ${y} v${h} C58 ${y+h} 42 ${x+h} 0 ${x+h} Z`};
  });
  return {left,right,height,bands};
}

// Split the longer side near half the total weight. Keep true areas even when
// a tiny file cannot fit a label. A separate picker always exposes every file.
export function fileMap(items:Tile[],width:number,height:number) {
  const result:{id:number;x:number;y:number;w:number;h:number}[]=[];
  const ids=items.map((_,i)=>i).filter(i=>items[i].value>0).sort((a,b)=>items[b].value-items[a].value);
  function layout(group:number[],x:number,y:number,w:number,h:number){
    if(!group.length)return;
    if(group.length===1){result.push({id:group[0],x,y,w,h});return;}
    const total=group.reduce((n,i)=>n+items[i].value,0);
    let a=items[group[0]].value,k=1;
    while(k<group.length-1 && a+items[group[k]].value/2<total/2)a+=items[group[k++]].value;
    const f=a/total,dx=w>=h?w*f:0,dy=w>=h?0:h*f;
    layout(group.slice(0,k),x,y,w>=h?dx:w,w>=h?h:dy);
    layout(group.slice(k),x+dx,y+dy,w-dx,h-dy);
  }
  layout(ids,0,0,width,height);
  return result;
}

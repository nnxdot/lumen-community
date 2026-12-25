import { describe, expect, it } from 'vitest';
import { readVisual, problem } from '../src/lib/markdown/visual';
import { calculate, costFlow, fileMap } from '../src/lib/markdown/interactive';

const parse=(type:string,args:object)=>readVisual(JSON.stringify({type,...args}));
describe('native interactive visual specs',()=>{
  it('retains validated inputs and a separate image choice',()=>{
    const v=parse('generative-controls',{template:'{heading}',images:['out/logo.svg','~/preview.webp'],controls:[
      {id:'heading',label:'Heading',type:'text',value:'Preview'},
      {id:'size',value:0.3,min:0,max:1,step:0.1},
      {id:'accent',type:'color',value:'#f03fff'},
      {id:'enabled',value:true},{id:'width',options:['S','M','L']},
    ]})!;
    expect(problem(v)).toBeNull();
    expect(v.interactive).toMatchObject({kind:'controls',fields:[{value:'Preview'},{value:0.3},{value:'#f03fff'},{value:true},{value:'S'}]});
  });
  it('rejects invalid fields, unsafe colours, duplicate names and excessive controls',()=>{
    for(const controls of [[{step:0}],[{id:'x'},{id:'x'}],[{id:'x',value:42,max:3}],
      [{type:'color',value:'url(file:///private)'}],[{options:['S'],value:'M'}],Array(13).fill({})]){
      expect(parse('controls',{controls})).toBeNull();
    }
  });
  it('compares two local images only',()=>{
    expect(parse('before-after',{before:'a.png',after:'b.svg'})?.interactive?.kind).toBe('before-after');
    for(const after of [undefined,'foo.html','https://example.org/shot.png','//host/image.png','data:foo.svg']){
      expect(parse('before-after',{before:'a.png',after})).toBeNull();
    }
  });
  it('accepts overlapping schedules and rejects invalid durations',()=>{
    expect(parse('build-lanes',{data:[{label:'A',duration:7},{label:'B',start:2,duration:2},{label:'C',duration:5}]})?.interactive)
      .toMatchObject({lanes:[{start:0},{start:2},{start:4}]});
    for(const duration of [-5,0,'5s',null])expect(parse('build-lanes',{data:[{label:'Build',duration}]})).toBeNull();
  });
  it('reconciles each side of a flow including repeated source-target pairs',()=>{
    const f=costFlow([{from:'A',to:'A',value:3},{from:'A',to:'A',value:1},{from:'B',to:'A',value:5},{from:'B',to:'C',value:0}]);
    expect(f.left.map(n=>n.value)).toEqual([4,5]);
    expect(f.right.map(n=>n.value)).toEqual([9,0]);
    expect(f.bands).toHaveLength(4);
    expect(parse('cost-flow',{data:[{from:'A',to:'B',value:-1}]})).toBeNull();
    expect(parse('cost-flow',{data:[{from:'A',to:'B',value:0}]})).toBeNull();
  });
  it('keeps proportional areas and project-relative file targets',()=>{
    const data=[{file:'src/app.ts',added:15,removed:2},{file:'tests/app.ts',added:2},{file:'tiny',value:1},{file:'empty',value:0}];
    const v=parse('file-map',{data})!.interactive!;
    if(v.kind!=='file-map')throw new Error('Expected a file map');
    for(const [w,h] of [[160,300],[900,230]]){
      const boxes=fileMap(v.tiles,w,h);
      expect(boxes).toHaveLength(3);
      for(const b of boxes)expect(b.w*b.h/(w*h)).toBeCloseTo(v.tiles[b.id].value/20);
    }
    for(const file of ['../private','file:///private','/etc/hosts','a\\b','https://example.org']){
      expect(parse('file-map',{data:[{file,value:1}]})).toBeNull();
    }
  });
  it('rejects unreadably large or incomplete datasets without reporting partial totals',()=>{
    expect(parse('file-map',{data:Array(501).fill({label:'x',value:9})})).toBeNull();
    expect(parse('cost-flow',{data:[{from:'A',to:'B',value:3},null]})).toBeNull();
    expect(readVisual('{"type":"calculator","controls":[')).toBeNull();
  });
});
describe('arithmetic only',()=>{
  const inputs=new Map([['x',3],['y',10]]);
  it('supports decimal rates, signed values, parentheses and precedence',()=>{
    expect(calculate('x * (y + 2) * .005',inputs)).toBeCloseTo(.18);
    expect(calculate('-x + y / 2 - -2',inputs)).toBe(4);
    expect(calculate('x / (y-10)',inputs)).toBeNull();
    expect(parse('calculator',{formula:'1 / x',controls:[{id:'x',value:0}]})?.interactive).toBeTruthy();
  });
  it('rejects arbitrary expressions and non-numeric controls',()=>{
    for(const f of ['globalThis.alert(1)','x.constructor','x=1','y[0]','x;1','4 y','x +','', 'z', '(2', '1'.repeat(257)]){
      expect(()=>calculate(f,inputs)).toThrow();
    }
    expect(parse('calculator',{formula:'x',controls:[{id:'x',type:'text',value:'3'}]})).toBeNull();
  });
});

import { affordable, metric, ordered, schedule, shares, trace } from '../src/lib/markdown/inspect';
import { selection } from '../src/lib/markdown/selections.svelte';

describe('visual comparisons and selections',()=>{
  it('keeps a shared denominator and rounds without inventing a percentage point',()=>{
    expect(shares([31,19,10])).toEqual([51.7,31.7,16.6]);
    expect(shares([1,1,1])).toEqual([33.4,33.3,33.3]);
  });
  it('distinguishes direction from desirability',()=>{
    const p={label:'Elapsed',id:0,value:102,previous:150};
    expect(metric(p).tone).toBe(0);
    expect(metric({...p,better:'lower'})).toEqual({label:'-48',tone:1});
    expect(metric({...p,better:'higher'}).tone).toBe(-1);
  });
  it('sorts numeric cells, preserves source order and skips mismatched units',()=>{
    const grid={head:['Stage','Before','After'],rows:[['A','1,024s','81s'],['B','9s','21s']]};
    expect(ordered(grid,3,-1,true).rows[0]).toEqual(['B','9s','21s','+12s']);
    expect(grid.rows[0][0]).toBe('A');
    grid.rows[0][1]='10ms';
    expect(ordered(grid,0,1,true).head).toHaveLength(3);
  });
  it('traces directed dependencies through cycles',()=>{
    const e=[{from:'A',to:'B'},{from:'B',to:'A'},{from:'B',to:'C'},{from:'D',to:'C'}];
    expect([...trace('B',e,true)]).toEqual(['B','A','C']);
    expect([...trace('B',e,false)]).toEqual(['B','A']);
  });
  it('preserves idle gaps and independent work when simulating a bottleneck',()=>{
    const data=[{label:'A',duration:20},{label:'B',start:0,duration:13},{label:'C',dependsOn:['A','B'],start:23,duration:5}];
    const spec=parse('build-lanes',{data})!.interactive!;
    if(spec.kind!=='build-lanes')throw Error();
    expect(schedule(spec.lanes,false,0,18)[2].end).toBe(21);
    expect(schedule(spec.lanes,true,0,18)[2].end).toBe(20);
    expect(spec.lanes[2].start).toBe(23);
    expect(parse('build-lanes',{data:[{label:'A',dependsOn:['B'],duration:1}]})).toBeNull();
    expect(parse('build-lanes',{data:[...data,{label:'D',duration:1,start:0,dependsOn:['C']}]})).toBeNull();
  });
  it('finds a discrete maximum even for a nonmonotonic formula with undefined results',()=>{
    const spec=parse('calculator',{controls:[{id:'x',min:0,max:10}],budget:4,formula:'(x-5)*(x-5)+0/x'})!.interactive!;
    expect(affordable(spec,[3],0)).toBe(7);
  });
  it('remembers recent values only in the same app, thread and card',()=>{
    const a={};
    selection(a,'t','1').selected='Run 1';
    expect(selection(a,'t','1').selected).toBe('Run 1');
    expect(selection({},'t','1').selected).toBeNull();
    expect(selection(a,'other','1').selected).toBeNull();
    expect(selection(a,'t','2').selected).toBeNull();
    for(let i=0;i<100;i++)selection(a,'t','other'+i);
    expect(selection(a,'t','1').selected).toBeNull();
  });
});

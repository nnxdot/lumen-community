import { describe, expect, it } from 'vitest';
import { mentions } from '../src/lib/teams/mentions';

const people = ['Ann', 'Anna', 'Ann Lee', '林', 'Ann'].map((label,i)=>({id:String(i),label,role:'member',online:0}));
const ids = (text:string, preferred='')=>mentions(text, people, preferred).flatMap(part=>part.id?[part.id]:[]);

describe('Teams mention display and delivery',()=>{
  it('selects the longest full member name and preserves surrounding punctuation',()=>{
    const text='(@Anna) @Ann Lee, please ask @林.';
    expect(ids(text)).toEqual(['1','2','3']);
    expect(mentions(text,people).map(part=>part.text).join('')).toBe(text);
  });
  it('does not notify on email addresses, partial names or member names inside other handles',()=>{
    expect(ids('person@Ann.net @Annabel @Ann-2 @Anna_test @@Ann @林木')).toEqual([]);
  });
  it('uses the chosen member when labels coincide',()=>{
    expect(ids('@Ann', '4')).toEqual(['4']);
    expect(ids('@Ann @Anna', '0')).toEqual(['0','1']);
  });
});

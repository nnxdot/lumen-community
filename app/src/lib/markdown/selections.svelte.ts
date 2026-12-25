// Deliberately in-memory. Never persist a user's edits in the message or sync
// them to another machine. Evict older cards and release everything with App.
class Selection {
  selected=$state<string|null>(null);
  base=$state<string|null>(null);
  sort=$state(-1);
  dir=$state(1);
  changes=$state(false);
  row=$state(-1);
  checks=$state<number[]>([]);
  remaining=$state(false);
  paired=$state(false);
  zoom=$state(false);
  split=$state(50);
  values=$state<(string|number|boolean)[]>([]);
  image=$state(0);
  version=$state<{image:number;values:(string|number|boolean)[]}>();
  index=$state(0);
  serial=$state(false);
  right=$state(false);
  other=$state(-1);
  files=$state<number[]>([]);
  cut=$state(0);
  down=$state(false);
}
const caches=new WeakMap<object,Map<string,Selection>>();
export function selection(app:object,thread:string|undefined,source:string){
  if(!thread||!source)return new Selection();
  let cache=caches.get(app);
  if(!cache)caches.set(app,cache=new Map());
  const key=thread+'\0'+source;
  const item=cache.get(key)??new Selection();
  cache.delete(key);
  cache.set(key,item);
  let size=0;
  for(const k of cache.keys())size+=k.length;
  while(cache.size>100||size>2000000){
    const first=cache.keys().next().value!;
    size-=first.length;
    cache.delete(first);
  }
  return item;
}
export type Picks=Selection;

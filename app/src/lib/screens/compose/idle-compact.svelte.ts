import type { ThreadShell } from '../../protocol/types';
import type { App } from '../../state/app.svelte';
import { compactSize, threadContext } from './context-controls';

// A provider can charge for summarisation. Enrol each provider on this device separately.
type Provider = string;
function load(provider:Provider) {
  try { return localStorage.getItem('lumen.backgroundCompact.'+provider)==='on'; } catch { return false; }
}
function initialPreferences() {
  const prefs:Record<string,boolean> = {codex:load('codex'),claude:load('claude')};
  const prefix='lumen.backgroundCompact.';
  try {
    for(const key of Object.keys(localStorage)){
      if(key.startsWith(prefix)&&load(key.slice(prefix.length)))prefs[key.slice(prefix.length)]=true;
    }
  } catch { /* Storage unavailable. */ }
  return prefs;
}
export const enabled = $state(initialPreferences());
export function compactEnabled(provider:Provider) {
  return enabled[provider] === true;
}
export function setCompact(provider:Provider,on:boolean) {
  enabled[provider]=on;
  try { localStorage.setItem('lumen.backgroundCompact.'+provider,on?'on':'off'); } catch { /* Session only */ }
}
export function eligible(s:ThreadShell) {
  return s.run==='idle' && !s.compacting && !s.queued && !s.waitingOn &&
    !s.sideOf && !s.scheduleId && !['question','request'].includes(s.attention.kind) &&
    !!s.context && compactSize(s)>0 && s.context.used >= compactSize(s)*0.85;
}
// An unconfirmed compaction may leave usage unchanged. Never use updatedAt alone as a retry trigger.
const tried = new Map<string,number>();
export function takeAttempt(s:ThreadShell) {
  const key = JSON.stringify([s.id,s.agentId]);
  if(!eligible(s) || tried.get(key)===s.context?.used) return false;
  if(tried.size>=500) tried.delete(tried.keys().next().value!);
  tried.set(key,s.context!.used);
  return true;
}

type Idle = {since:number;updated?:number;draft:boolean};
const recent=new WeakMap<App,Map<string,Idle>>();

// Keep the set small and in memory. Never enumerate the inbox or open a thread to measure it.
export function observeIdle(app:App,id:string,draft:boolean) {
  const shell=app.shells.get(id);
  const provider=threadContext(app,shell);
  if(!provider||!compactEnabled(provider))return;
  const list=recent.get(app)??new Map<string,Idle>();
  recent.set(app,list);
  list.delete(id);
  if(list.size>=16)list.delete(list.keys().next().value!);
  list.set(id,{since:Date.now(),updated:shell?.updatedAt,draft});
}

export function watchIdle(app:App){
  if (!Object.values(enabled).some(Boolean)) {recent.delete(app);return;}
  let stopped=false,running=false;
  async function check(){
    if(running||stopped||document.hidden||app.status!=='open'||app.guest)return;
    const list=recent.get(app);
    if(!list)return;
    for(const [id,idle] of list){
      const shell=app.shells.get(id);
      const provider=threadContext(app,shell);
      if(!shell||!provider||!enabled[provider]){list.delete(id);continue}
      if(shell.updatedAt!==idle.updated || idle.draft || !eligible(shell)){
        idle.since=Date.now(); idle.updated=shell.updatedAt;continue;
      }
      if(Date.now()-idle.since<90000||app.keptContext.get(id)===idle.updated||!takeAttempt(shell))continue;
      running=true;
      try {
        const r=await app.engine.call('thread.context',{id,action:'get'});
        if(!stopped&&!document.hidden&&r.resumable&&app.status==='open'&&!app.guest&&
          app.shells.get(id)===shell&&list.get(id)===idle&&enabled[provider]&&
          app.keptContext.get(id)!==idle.updated&&shell.updatedAt===idle.updated&&eligible(shell))
          await app.engine.call('thread.context',{id,action:'compact'});
      } catch { /* Never replay a potentially accepted request. */ }
      finally {running=false}
      return;
    }
  }
  const timer=setInterval(check,15000);
  return ()=>{stopped=true;clearInterval(timer)};
}

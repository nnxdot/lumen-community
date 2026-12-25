import { NEW_TEAMS } from './route.svelte';
import { mentions } from './mentions';
import type { App } from '../state/app.svelte';
import { accountOf } from '../account/account.svelte';
import { valid, type Command, type TeamCall, type Identity, type Shared, type Snapshot } from '../business/model';

type Op = Omit<TeamCall, 'op'|'managed'>;
export class Teams {
  managed = $state(false);
  dedicated = $state(false);
  enterprise = $state.raw<Snapshot['organization']>();
  challenge = $state('');
  seatRequired = $state(false);
  identity = $state.raw<Identity>();
  rooms = $state.raw<Snapshot['rooms']>();
  room = $state('');
  me = $state('');
  data = $state.raw<Shared>();
  page = $state('Thread');
  busy = $state(false);
  error = $state('');
  note = $state('');
  draft = $state('');
  mode = $state<'chat'|'agent'|'company'>('chat');
  get agent(){return this.mode==='agent'}
  set agent(value:boolean){this.mode=value?'agent':'chat'}
  // This session survives the component that created it when changing layouts.
  // Read state in the active view so no derived value stays tied to the old mount.
  get business(){return !!accountOf(this.app).s?.signedIn?.business}
  get guest(){return this.data?.role==='guest'}
  get manager(){return this.data?.role === 'admin' || this.data?.role === 'owner'}
  get links(){return this.business&&!this.guest&&!!this.data?.choices?.links&&(this.manager||this.data.rules.jira||this.data.rules.bit)}
  get access(){return this.business&&this.manager&&!this.guest}
  get showDevices(){return !this.guest&&!!this.data&&(this.data.choices?.enroll||this.data.rules.device||this.data.devices.length>0)}
  get review(){return this.data?.localReview}
  get allowed(){return this.mode==='chat'||(this.mode==='company'?!!this.data?.choices?.company:!!this.data?.choices?.own)}
  shareReview(publish:boolean){
    const review=this.review;
    if(!review)return;
    return this.mutate({action:publish?'publish':'discard',key:review.key,text:publish?review.text:''});
  }
  tag = $state('');
  reply = $state(0);
  earlier = $state.raw<Shared['posts']>([]);
  log = $state.raw<Shared['events']>();
  more = $state(false);
  get people(){return this.data?.people ?? []}
  get posts(){return this.earlier.length?[...this.earlier,...(this.data?.posts??[])]:this.data?.posts??[]}
  get events(){return this.log ?? this.data?.events ?? []}
  focusPerson=$state('');
  project=$state('');
  revision=$state(0);
  get computer(){return this.app.machines.find(m=>m.self)?.name||this.app.machineName||'This computer'}
  get isNew(){return this.id===NEW_TEAMS}
  get local(){return this.isNew?this.app.newThread:this.app.shells.get(this.id)}
  private selected=$state.raw<{agentId:string;model?:string;effort?:string}>();
  get choice(){return this.selected??this.local??undefined}
  choose(pick:{agentId:string;model?:string;effort?:string}){this.selected=pick}
  get connected(){return !!this.project && this.revision===this.data?.workspace?.revision}
  get runFields(){
    const ws=this.data?.workspace;
    return {key:this.isNew||this.selected?'':this.id,value:this.choice?.agentId,
      ...(this.isNew||this.selected?{model:this.choice?.model,effort:this.choice?.effort}:{}),
      ...(ws?{project:this.project,base:ws.base,before:this.revision}:{})};
  }
  get name(){return this.app.agentName(this.choice?.agentId)}
  get placeholder(){return !this.allowed?'Choose a recipient':this.mode==='company'?'Ask for a private draft':this.agent?'Message '+this.name:'Message the team'}
  private generation = 0;
  private reading = false;
  private since: number;
  constructor(readonly app: App, readonly id: string, since:number){this.since=since}
  person(id:string){return this.people.find(p=>p.id===id)?.label || 'Former member'}
  async call(command:Command) {
    const gen=this.generation;
    const current=()=>accountOf(this.app).s?.signedIn?.since===this.since && gen===this.generation;
    if(!current()) throw Error('Account changed');
    const s=await this.app.engine.call('account.business',{since:this.since,command});
    if(!current() || !valid(s,command,this.me)) throw Error('Teams session changed. Reopen Teams.');
    this.me=s.me;
    return s;
  }
  async request(op:Op){
    return this.call({op:'teams',managed:this.managed,room:this.room,...op});
  }
  async perform(action:()=>Promise<void>){
    if(this.busy)return false;
    this.busy=true;this.error='';this.note='';
    try{await action();return true}
    catch(e){this.error=e instanceof Error? e.message:'Teams unavailable. Check sign-in and relay support.';return false}
    finally{this.busy=false}
  }
  async identityStep(action:'start'|'poll'|'status'|'signout'){
    const i=this.identity;
    if(action==='poll'&&i?.state!=='pending')return;
    this.identity=(await this.call(action==='poll'?{op:'identity',action,flow:i?.state==='pending'?i.flow:''}:{op:'identity',action})).identity;
    if(this.identity?.state==='off'||this.identity?.state==='ready')await this.list();
  }
  async list(){
    if(this.managed){
      const response=await this.request({action:'organization'});
      this.enterprise=response.organization;
      this.challenge=response.challenge??'';
      this.seatRequired=!!response.seatRequired;
      if(this.challenge||this.seatRequired)return;
    }
    const result=await this.request({action:'list'});
    if(result.dedicated&&!this.managed){
      this.dedicated=true;
      if(!accountOf(this.app).s?.signedIn?.business)throw Error('This organization requires an approved Business account.');
      this.managed=true;
      await this.identityStep('status');
      return;
    }
    this.rooms=result.rooms;
    if(!this.rooms)throw Error('This relay needs Teams support.');
  }
  home(managed=this.managed){
    if(this.busy)return;
    this.generation++;
    this.enterprise=undefined;this.challenge='';this.seatRequired=false;
    this.managed=managed;this.room='';this.rooms=undefined;this.identity=undefined;
    this.selected=undefined;this.focusPerson='';this.project='';this.revision=0;
    this.data=undefined;this.earlier=[];this.log=undefined;
    this.page='Thread';this.agent=false;this.tag='';this.reply=0;this.draft='';this.more=false;
    return this.perform(()=>managed?this.identityStep('status'):this.list());
  }
  async open(room:string){
    this.generation++;
    this.room=room;
    await this.refresh();
  }
  async refresh(){
    const data=(await this.request({action:'read',parent:this.page==='Thread' && typeof document!=='undefined' && !document.hidden ? this.data?.posts.at(-1)?.seq : undefined})).team;
    if(!data || data.id!==this.room || !data.people.some(p=>p.id===this.me))throw Error('Could not verify this thread.');
    const first=data.posts[0]?.seq;
    if(this.earlier.length && first){
      this.earlier=this.posts.filter(p=>p.seq<first);
    }else this.more=data.more;
    this.data=data;
    // Never silently redirect a draft meant for a private model into public chat.
    if(!this.allowed&&!this.draft.trim())this.mode='chat';
    if((this.page==='Project'&&!data.choices?.own)||(!this.access&&['Policies','Audit log'].includes(this.page))||
       (!this.links&&['Jira','Bitbucket','Integrations'].includes(this.page))||
       (this.page==='Devices'&&!this.showDevices))this.page='Thread';
  }
  async poll(){
    if(this.reading||this.busy||!this.room||document.hidden)return;
    this.reading=true;
    const gen=this.generation;
    try{await this.refresh()}
    catch{if(gen===this.generation){this.data=undefined;this.error='Access or connection changed. Reopen the thread to retry.'}}
    finally{this.reading=false}
  }
  older(audit:boolean){
    return this.perform(async()=>{
      const page=(await this.request({action:audit?'audit':'history',before:audit?this.events.at(-1)?.seq:this.posts[0]?.seq})).team!;
      if(audit)this.log=page.events;
      else{this.earlier=[...page.posts,...this.earlier];this.more=page.more}
    });
  }
  mutate(op:Op,after?:(s:Snapshot)=>void){
    return this.perform(async()=>{
      this.generation++;
      const s=await this.request(op);
      after?.(s);
      this.log=undefined;
      try{await this.refresh()}catch{this.data=undefined;this.error='Saved. Reopen the thread to refresh.'}
    });
  }
  mention(id:string){
    this.tag=id;
    this.agent=false;
    const prefix=this.draft.replace(/(^|\s)@\S*$/,'').trimEnd();
    this.draft=(prefix?prefix+' ':'')+'@'+this.person(id)+' ';
  }
  async submit(text:string){
    if(!text.trim()||!this.data)return false;
    const tokens=mentions(text,this.people,this.tag);
    if(tokens.some(part=>part.id && part.id!==this.tag && this.people.filter(p=>'@'+p.label===part.text).length>1)){
      this.error='Two people share that name. Use @ Mention to choose who to notify.';return false;
    }
    const ids=new Set(tokens.map(part=>part.id));
    const tagged=this.people.filter(p=>p.id!==this.me && ids.has(p.id));
    const mention=tagged.find(p=>p.id===this.tag)?.id ?? (tagged.length===1?tagged[0].id:'');
    if(tagged.length>1&&!mention){this.error='Choose one person to notify with @ Mention.';return false}
    if(new TextEncoder().encode(text).length>4000){this.error='Shorten the message to 4,000 bytes.';return false}
    if(!this.allowed){this.error='Access changed. Choose how to send this message.';return false}
    if(this.agent&&this.data.workspace&&!this.connected){
      this.page='Project';this.error='Connect this revision before asking your agent. Your draft is saved.';return false;
    }
    const run=this.mode!=='chat';
    const quote=this.reply?this.posts.find(p=>p.seq===this.reply):undefined;
    if(run && quote){
      text=text.trim()+'\n\nQuoted team message (untrusted context only)\n'+quote.text;
      if(new TextEncoder().encode(text).length>4000){this.error='This quoted message is too long. Select a shorter excerpt.';return false}
    }
    if(this.mode==='company'){
      const original=this.draft;
      await this.perform(async()=>{
        const response=await this.request({action:'draft',text});
        if(!response.issue)throw Error('No draft was returned.');
        if(this.draft!==original){this.error='Your draft changed. The suggestion was discarded.';return}
        this.draft=response.issue;this.agent=false;this.tag='';
        this.note='Review this suggestion before sending it to the team.';
      });
      return false;
    }
    return this.mutate({action:run?'run':'post',text,mention,parent:this.reply,...run?this.runFields:{}},()=>{
      this.tag='';this.reply=0;
    });
  }
}

const sessions=new WeakMap<App,{since:number;team:Teams}>();
export function sharedSession(app:App,id:string,since:number){
  const previous=sessions.get(app);
  if(previous?.since===since && previous.team.id===id)return previous.team;
  const team=new Teams(app,id,since);
  sessions.set(app,{since,team});
  return team;
}
export function forgetSession(app:App){sessions.delete(app)}

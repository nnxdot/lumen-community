<script lang="ts">
  // A held row says which thread it is (round 9, drawing polish10-phone p9): a finger's sheet for a thread starts with
  // the thread itself, its picture, its title, who asks and how long it has waited; a request's answer is its two big
  // keys, Deny and Allow once, the request page's own (Allow 1.6 times Deny's width, UI-RULES section 6).
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import AgentIcon from '../ui/AgentIcon.svelte';
  import ListPicture from '../ui/ListPicture.svelte';
  import { cometColour } from '../ui/comet';
  import StateLabel from '../ui/StateLabel.svelte';
  import { age } from '../time';
  import { KEY_ICON, W, rowLabel } from '../words';

  let { id, onAnswer }: { id: string; onAnswer: (allow: boolean) => void } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const kind = $derived(s?.attention.kind ?? 'none');
  const lab = $derived(s ? rowLabel(kind, { detail: s.attention.detail, tool: s.attention.tool, addon: s.attention.addon, files: s.change?.files, run: s.run, done: s.done, helpers: s.waitingOn?.agents }) : null);
  const waiting = $derived(!!s && !s.done && (kind === 'request' || kind === 'question'));
  const when = $derived(s ? age(kind === 'none' ? s.updatedAt : s.attention.at, app.minute) : '');
  const asks = $derived(!!s && !s.done && kind === 'request' && !app.answers.has(id));
  const bot = $derived(app.isBot(s?.agentId));
</script>

{#if s}
  <div class="hh9">
    <ListPicture project={app.project(s.projectId)} live={s.run === 'working'} badge={s.done ? 'done' : kind === 'working' || kind === 'none' || kind === 'stopped' ? undefined : kind} seed={'h' + id} box={40} bot={bot ? app.face(s.agentId) : undefined} colour={cometColour(s.agentId, bot)} icon={lab?.kind === 'running' ? 'terminal' : 'pencil'} />
    <span class="hh9t">
      <b class="ell bidi" class:unt={!s.title}>{s.title || W.untitled}</b>
      <span class="hh9w">{#if !bot}<AgentIcon agentId={s.agentId} size={13} />{/if}<span class="ell">{app.agentName(s.agentId)}</span>{#if lab}<StateLabel kind={lab.kind} word={lab.word} />{/if}</span>
    </span>
    <span class="hh9a num" class:wt={waiting}>{waiting ? W.waitingFor(when) : when}</span>
  </div>
  {#if asks}
    <div class="hh9k">
      <button class="btn out deny k" onclick={() => onAnswer(false)}><Icon name={KEY_ICON.deny} size={17} />{W.deny}</button>
      <button class="btn pri allow k" onclick={() => onAnswer(true)}><Icon name={KEY_ICON.allow} size={17} />{W.allowKey('once')}</button>
    </div>
  {/if}
  <div class="cxsep" role="separator"></div>
{/if}

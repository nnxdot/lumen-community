<script lang="ts">
  import Ask from './Ask.svelte';
  import Locations from './compose/Locations.svelte';
  import { effects } from '../effects.svelte';
  import './compose/compact41.css';
  import { plainName } from '../daybreak';
  import Daybreak from '../ui/Daybreak.svelte';
  // The composer: grows to 8 lines, Enter sends, Shift+Enter is a new line, Stop while the agent works.
  // Round 5 (POLISH.md 63): one taller box; at the left the attach key and the access key (AccessMenu, each level in
  // words, Full access held); at the right one key for agent and model (ModelMenu; with its effort inside it again since round 17), then Send as a round key
  // in the accent once there is something to send, and Stop beside it while the agent works. Under the box on a
  // computer, the keys that work there and what a message sent now will do. `big` is New thread's pop-up (62): a large
  // field with Attach, Saved prompts and Files under it, its choices and its Start key the pop-up's own (`submit`).
  // Round 2 (PROTOCOL-2.md), each part only where the engine has it: files and pictures by the + key, by paste and
  // by drop; "@" lists the folder's files and "/" the thread's commands and the saved prompts; while the agent
  // works a message goes in after its current step where the agent can be told, or waits for the reply's end; the
  // send key's menu (right-click, or hold on a touch screen) has Send now, Queue it and Send later.
  // Round 9 (lane turnui, docs/reports/R9-TURNUI.md): on a phone and the Fold the box asks for one line and has one
  // round key, Stop while it is empty and the agent works, Send once something is typed (p1); the agent menu says why
  // the other agents are off while one works (p16); ↑ and ↓ in an empty box walk back through what was sent before
  // (THREAD-41); a paste of 32 KB or more is attached as a text file (THREAD-40); the send key's menu can send the
  // words in a new thread (THREAD-45); a long thread offers a fresh start with a recap (FreshStrip, THREAD-44); the
  // context gauge (ContextGauge, THREAD-23); beside Preview the access key folds to its icon first (p6).
  import { visibleWait } from './steps/helper-wait';
  import { split } from './side/split-ids.svelte';
  import { sidesOf } from './side/side.svelte';
  import { ContextMenu, DropdownMenu } from 'bits-ui';
  import VoiceSlot from '../voice/Slot.svelte';
  import { remember } from '../state/memory.svelte';
  import { tick, onDestroy } from 'svelte';
  import { goNext } from '../phone/actions';
  import { saveReplyFiles, restoreReplyFiles } from './compose/reply-files.svelte';
  import InlineQuote from './thread/InlineQuote.svelte';
  import { splitReply, withReply } from '../state/inline-reply';
  import { predictions } from './compose/predictions';
  import { moveOn, sendWindow } from './compose/writing-aids';
  import { options } from './compose/writing-options.svelte';
  import { activeField, forgetRemoved } from './compose/capture';
  import { wrapSelection } from './compose/inline-draft';
  import { offerPrompt, promptOffer } from './compose/prompt-offer.svelte';
  import { readPrompt } from './compose/prompt-link';
  import ComposerSettings from './compose/ComposerSettings.svelte';
  import { mirrorField } from './compose/mirror';
  import DraftPreview from './compose/DraftPreview.svelte';
  import { useApp } from '../state/context';
  import { depleted, draftFast, fastModel, setDraftFast } from './compose/fast';
  import FastBadge from './compose/FastBadge.svelte';
  import ResetTickets from './ResetTickets.svelte';
  import { agentsOn, newThreadMachine, refreshModels } from '../state/machine-agents.svelte';
  import { ACCESS_LEVELS } from '../protocol/types';
  import AgentPic from '../ui/AgentPic.svelte';
  import Icon from '../ui/Icon.svelte';
  import AccessMenu from './compose/AccessMenu.svelte';
  import ModelMenu from './compose/ModelMenu.svelte';
  import { modelWords } from '../model-name';
  import './compose/r18-attach.css';
  import { effortLevels, keptEffort } from './compose/effort-key';
  import { commitPick, heldWords } from './compose/pick';
  import { WC, effortName } from '../words-compose';
  import { helpersAtWork, whenSent } from './compose/helpers-at-work';
  import { keep, recall } from '../state/newpick';
  import Menu from '../ui/Menu.svelte';
  import PreviewMenu from '../preview/PreviewMenu.svelte';
  import { newPage, PagePrefs, previewHold, recentPages } from '../preview/recent.svelte';
  import ComposerPop, { type PopItem } from './ComposerPop.svelte';
  import { popRefs } from './thread/poprefs';
  import { addonExpand, addonPut, addonSlashItems, hasAddonSlash, primeAddonSlash } from '../addons/screens/composer';
  import LaterDialog from './LaterDialog.svelte';
  import { promptRange } from './compose/saved-prompts';
  import PromptShortcuts from './compose/PromptShortcuts.svelte';
  import PromptsDialog from './PromptsDialog.svelte';
  import { W } from '../words';
  import { byKey } from '../ui/input';
  import DraftChips from './compose/DraftChips.svelte';
  import { WW } from '../words-work';
  import { attach, attachPaths, clearDrafts, findFiles, loadPrompts, lumenCommand, sendLater, sendWith, steer, steers, work } from '../state/work.svelte';
  import { knownShell } from '../shell/index';
  import { botItems, mentionBot } from '../bots/mention';
  import { WE } from '../words-effects';
  import { doingNow } from './writing';
  import { WT9 } from './compose/words-turn';
  import { earlier, LONG_PASTE, pastedFile, sendInNew } from './compose/turn';
  import EndCard from './endcard/EndCard.svelte';
  import CompactMenu from './compose/CompactMenu.svelte';
  import { cardOf as questionCard, composerQuestion, answerWithFiles } from './cards/qstate.svelte';
  import { observeIdle } from "./compose/idle-compact.svelte";
  import { compactShortcut, idleChoice, idleMs, threadContext } from './compose/context-controls';
  import ContextGauge, { contextWords } from './compose/ContextGauge.svelte';
  import { WC14 } from './compose/words-r14';
  import { SendCostPart } from '../state/lazy.svelte';
  import { threadItems, mentionPut, linkMentions, unlinkMentions } from '../newthread/mention-threads';
  import { chipWords, clearKinds, forHelpersOnly, kindPut, mentionsIn, modelItems, projectItems } from '../newthread/mention-kinds';
  import { WMN } from '../newthread/words-mentions';
  import { handoff } from '../undo/key.svelte';
  // Round 10 (lane r10-thread): on a computer, while a request waits in the thread, the box is its "what to do
  // instead": sending what is typed denies the request with those words (PROTOCOL.md pending.answer's note).
  import { addonRequest, answerWithWords, waitingRequest } from './thread/answer-box';
  import { WT10 } from './thread/words-r10';
  import { fitRow } from '../phone/fit-row';
  // R24-PETS.md: the composer pet on the box's top edge (nothing at all while no pet is chosen).
  import ComposerPet from '../pets/ComposerPet.svelte';
  // Round 26 (lane composer): the keys inside the box (33), the X on an attachment (15, 16), the side box (20).
  import './compose/r26-box.css';
  import AccessChip from '../ui/AccessChip.svelte';
  import { awayNow, waitingFor } from '../offline/reach';
  import WaitLine from '../offline/WaitLine.svelte';
  import NextLine from './thread/NextLine.svelte';
  import { sideSend, type SideBox } from './side/side-box';
  import { teamViews } from '../teams/enabled';
  import { NEW_TEAMS, openTeams, canOpenTeams } from '../teams/route.svelte';
  import { WC26 } from '../words-r26-composer';

  /** off: while a thread's computer can't be reached (devices/far.ts), Send is off and this says why under the box;
   *  what is written stays. */
  // nkey (round 25, lane draft): New thread's draft key, so each draft keeps its own files and named mentions.
  // side (round 26, Sam's 20): a side chat's, a second opinion's or a helper's own thread, which is in no list and is
  // not the thread on screen: its shell and its conversation come from screens/side/side.svelte.ts. The box is this
  // one, whole; what a side thread can't do (another agent, another level) is left out as for an agent that can't.
  let { team, id, big = false, off = '', onNewAgent, nkey, side }: { team?: import("../teams/route.svelte").TeamComposer; id?: string; big?: boolean; off?: string; onNewAgent?: (id:string) => void; nkey?: string | null; side?: SideBox } = $props();
  const app = useApp();
  const wk = work(app);
  const personalControls = $derived(!team);
  const s = $derived(side ? side.shell : id ? app.shells.get(id) : undefined);
  const pv = $derived(!team && !side && id && app.has('preview') ? s?.preview : undefined);
  const pages = $derived(recentPages(pv));
  const prefKey = $derived(pages.length ? s?.machineId + '.' + id : '');
  const pagePrefs = $derived(prefKey ? new PagePrefs(prefKey) : null);
  const unseen = $derived(pagePrefs && newPage(pv) && newPage(pv) !== pagePrefs.value.seen);
  let plusOpen = $state(false);
  let historyOpen = $state(false);
  $effect(() => {
    if (!plusOpen) historyOpen = false;
    else if (historyOpen && pagePrefs && unseen) pagePrefs.save(newPage(pv));
  });
  function previewShortcut() {
    if (pagePrefs) historyOpen = true;
  }
  const v = $derived(side ? side.view : id && app.detail?.id === id ? app.detail : null);
  const agentId = $derived(s?.agentId ?? app.newThread?.agentId);
  const agent = $derived(agentsOn(app, s ? s.machineId : newThreadMachine(app))?.find(a => a.id === agentId) ?? app.agent(agentId));
  const name = $derived(app.agentName(agentId));
  const working = $derived(personalControls && (s?.run === 'working' || s?.run === 'waiting'));
  const tell = $derived(!!id && (side ? app.has('steer') && s?.run === 'working' && (app.has('steer-all') || !!agent?.can?.includes('steer')) : steers(app, id)));
  // r27-steer (97): a plain send while its helpers work goes in now only where the agent takes words mid-reply; the
  // steer key goes in now for every agent (`tell`).
  const midReply = $derived(!!agent?.can?.includes('steer'));
  const question = $derived(!team && !side && id ? composerQuestion(v?.pending[0], app.answers.has(id)) : undefined);
  const answerPage = $derived(question ? questionCard(question).page : undefined);
  // Round 26 (Sam's 33): the thread's computer is away (offline/reach.ts): Send shows a clock, what is typed waits in
  // the outbox and goes when it is back, and Stop is not offered.
  const away = $derived(team || side ? null : awayNow(app, id));
  // On a computer the line under the box says what a message sent now will do, so the field says only whom it is for.
  const hints = $derived(!!id && !side && app.layout === 'computer' && !off);
  // A phone and the Fold (p1): one round key, and a box that asks for one line.
  const touch = $derived(app.layout !== 'computer');
  // The oldest request waiting in this thread, on a computer (thread/answer-box.ts).
  const asking = $derived(!team && id && !big && !side ? waitingRequest(app, id) : undefined);
  // Round 19 (addfix): an add-on's request is answered only by its own keys; the box sends as a message.
  const addonAsks = $derived(!team && id && !big && !side && !asking ? addonRequest(app, id) : undefined);
  // r17-steer: while it works a message waits in the queue; Send now or the steer key (⌘↵, Ctrl ↵) sends it into the reply.
  // r24-steer: while any of its helpers works (sub-agents of every kind, commands left running, watches, Lumen's own
  // helpers) a message goes to the agent now where it can be told, and the helpers keep working (compose/helpers-at-work.ts).
  const knownHelpers = $derived(id && working ? sidesOf(app).byOwner.get(id) ?? [] : []);
  const wait = $derived(visibleWait(s?.waitingOn, v?.lastAgent?.steps ?? [], knownHelpers));
  const helpers = $derived(id && working ? helpersAtWork(v?.entries, wait, knownHelpers) : 0);
  const whenWorking = $derived(asking ? WT10.answers : working && !question ? whenSent({ agent: name, tell, midReply, helpers, waitingAgents: wait?.agents ?? 0, mac: app.os === 'mac' }) : addonAsks ? WT10.addonAbove : '');
  const placeholder = $derived(team ? team.placeholder :
    !id ? W.whatShouldItDo : asking ? WT10.instead(name) : addonAsks && touch ? WT10.addonAbove : question ? WC14.ownWords(name) : working && !hints && !touch ? (app.has('steer') ? WW.queuePlaceholder(name) : W.messageWorking(name)) : W.message(name),
  );
  const nt = $derived(id ? null : app.newThread);
  const modelId = $derived(id ? s?.model : nt?.model);
  const model = $derived(app.modelName(agentId ?? '', modelId, agent));
  const speedMachine = $derived(s?.machineId ?? newThreadMachine(app));
  const speedAgent = $derived(agentsOn(app, speedMachine)?.find(a => a.id === agentId));
  const offer = $derived(!app.guest && !away ? fastModel(speedAgent, modelId) : undefined);
  const draftSpeed = $derived(nt && draftFast(nt, speedMachine));
  const fastModels = $derived(s?.fastModels ?? (draftSpeed ? [draftSpeed] : []));
  const fastOn = $derived(!!offer && fastModels.includes(offer.id));
  const limits = $derived(!app.guest && !away && (!speedMachine || app.machine(speedMachine)?.self)
    ? app.usage.find(u => u.agentId === agentId) : undefined);
  // Expire the shortcut on time even if no reply is running and the app clock is idle.
  let showReset = $state(false);
  $effect(() => {
    const u = limits;
    let timer: ReturnType<typeof setTimeout> | undefined;
    function check() {
      const now = Date.now();
      const active = depleted(u, now);
      showReset = active;
      if (!active || !u) return;
      const next = Math.min(...u.windows.map(w => w.usedPct >= 100 && w.resetsAt && w.resetsAt > now ? w.resetsAt : Infinity));
      if (Number.isFinite(next)) timer = setTimeout(check, Math.min(next - now, 2_147_483_647));
    }
    check();
    return () => clearTimeout(timer);
  });
  async function toggleFast(model: string, on: boolean) {
    if (model !== offer?.id) return;
    if (id) {
      if (!await app.setFast(id, on)) return;
    } else setDraftFast(app, model, on);
    if (touch) app.say(on ? 'Fast on · May cost more' : 'Fast mode off');
  }
  $effect(() => {
    const a = agentId, machine = speedMachine;
    if (!a || app.guest || app.status !== 'open' || !['claude', 'codex'].includes(a.split('~')[0])) return;
    const refresh = () => {
      if (!document.hidden) void refreshModels(app, machine, a);
    };
    const timer = setInterval(refresh, 120_000);
    document.addEventListener('visibilitychange', refresh);
    window.addEventListener('focus', refresh);
    return () => {
      clearInterval(timer);
      document.removeEventListener('visibilitychange', refresh);
      window.removeEventListener('focus', refresh);
    };
  });
  const effort = $derived(id ? s?.effort : nt?.effort);
  // Round 17: the chosen level's name in the one key, only where the model offers it.
  const effortWord = $derived(effort && effortLevels(agent, modelId).includes(effort) ? effortName(effort) : undefined);
  const access = $derived(id ? s?.access : nt?.access);
  // New thread: the project's remembered choices (state/newpick.ts), once for each project it is pointed at.
  $effect(() => {
    if (!id && app.newThread) recall(app);
  });
  const setNew = (over: Partial<NonNullable<typeof app.newThread>>) => app.newThread && (app.newThread = { ...app.newThread, ...over });
  function chooseAgent(a: string) {
    if (id) return void app.setAgent(id, a);
    if (onNewAgent) return onNewAgent(a);
    setNew({ agentId: a, model: undefined, effort: undefined, ...app.startsWith(a, agentsOn(app, newThreadMachine(app))?.find(row => row.id === a)) });
  }
  // Round 15: another model keeps the effort where it has that level, else takes its nearest (compose/effort-key.ts).
  function chooseModel(m: string) {
    const k = keptEffort(effort, effortLevels(agent, modelId), effortLevels(agent, m));
    if (id) return void app.setModel(id, m, k);
    setNew({ model: m, ...(k !== undefined ? { effort: k || undefined } : {}) });
  }
  const dkey = $derived(team ? 'team:' + team.room : id ?? (nkey ? `new:${nkey}` : 'new'));
  const drafts = $derived(wk.drafts.get(dkey) ?? []);
  const uploading = $derived(drafts.some((d) => !d.attachment && !d.error));
  const ready = $derived(drafts.filter((d) => d.attachment).map((d) => d.attachment!.id));
  const canAttach = $derived(!team && app.has('attachments') && (!question || app.has('question-files')));
  const canPrompts = $derived(app.has('prompts'));

  let ta: HTMLTextAreaElement | undefined = $state();
  let fileIn: HTMLInputElement | undefined = $state();
  let cameraIn: HTMLInputElement | undefined = $state();
  const canCapture = $derived(app.client || touch);
  // A cached thread can be drawn before its fresh draft arrives. Follow the view on
  // every restore, including an empty draft. New-thread drafts have their own store.
  // svelte-ignore state_referenced_locally
  const initial = id ? '' : (app.newThread?.text ?? '');
  let text = $derived(team ? team.draft : id ? (v?.draft ?? '') : initial);
  // r20-mentions: the models and projects the words name now (mention-kinds.ts); read again as the words change.
  const kinds = $derived(app.has('mentions-typed') ? mentionsIn(dkey, text) : []);
  let later = $state(false);
  let composing = $state(false);
  let sending = $state(false);
  let dismissed = $state('');
  let pickedFiles = $state<{ box: string; paths: string[] }>({ box: '', paths: [] });
  let tools = $state<{ from: number; to: number; value: string; key: string }>();
  function showTools() {
    undo();
    tools = { from: ta?.selectionStart ?? 0, to: ta?.selectionEnd ?? 0, value: text, key: dkey };
  }
  function updateDraft(value: string, pos: number, end = pos) {
    if (composing) return;
    undo();
    back = -1;
    closePop();
    text = value;
    keepText();
    void tick().then(() => {
      if (ta && ta.value === value) {
        ta.focus({ preventScroll: true });
        ta.setSelectionRange(pos, end);
      }
    });
  }
  $effect(() => {
    if (team || side || !id || !v || !ta) return;
    return activeField(v.composer, {
      read: () => composing || !ta ? undefined : { value: text, pos: ta.selectionStart },
      put: updateDraft,
      insertPrompt,
    });
  });
  $effect(() => {
    if (!team && v && !side && !sending) forgetRemoved(v.composer, text);
  });
  function wrap(kind: 'terminal' | 'code') {
    if (!tools || tools.key !== dkey || tools.value !== text) return;
    const result = wrapSelection(text, tools.from, tools.to, kind);
    tools = undefined;
    if (result) updateDraft(result.text, result.pos);
  }
  /** Where ↑ and ↓ are in the earlier prompts (THREAD-41); -1 while typing fresh. */
  let back = -1;
  let managing = $state(false);
  let dragging = $state(false);
  // Round 10: reached by the keyboard, the box wears the app's one focus ring (the request's own field had it; the box
  // is that field now, styles/r10-thread.css).
  let kbf = $state(false);
  $effect(() => {
    // Run after the value is in the DOM, including on remount and remote refresh.
    void text;
    grow();
  });
  $effect(() => {
    if (canPrompts) void loadPrompts(app);
  });
  // Round 9 (lane undo): Undo This Turn puts the turn's prompt back here, when the box is empty.
  $effect(() => {
    const d = handoff.draft;
    if (!team && d && id && d.id === id) {
      handoff.draft = null;
      if (!text.trim()) {
        const restored = splitReply(d.text);
        text = restored.text;
        keepText();
        if (restored.reply) v?.composer.setReply(restored.reply);
        tick().then(() => ta?.focus());
      }
    }
  });
  $effect(() => {
    void app.focusComposer;
    if (app.focusComposer && !side) tick().then(() => ta?.focus());
  });

  // ---------- "@" and "/" ----------
  type Pop = { kind: '@' | '/'; from: number; query: string };
  let pop = $state.raw<Pop | null>(null);
  let popItems = $state.raw<PopItem[]>([]);
  let popAt = $state(0);
  // Round 27 (D2): this box's own id for its list, so two boxes never share one (ComposerPop.svelte popRefs).
  const popUid = $props.id();
  const popBase = `cpop-${popUid}`;
  let asked = 0;
  let findT: ReturnType<typeof setTimeout> | undefined;
  /** What is being typed just before the caret: "@quer" anywhere, "/comm" at the start. */
  function readPop() {
    if (team) return closePop();
    if (!ta || composing) return;
    const c = ta.selectionStart ?? text.length;
    if (ta.selectionEnd !== c) return closePop();
    const before = text.slice(0, c);
    // r20-mentions: a model's or project's name may be two or three words ("@gemini flash"); a query of more than one
    // word that finds nothing closes the list (it was a mention followed by words).
    const at = (app.has('mentions-typed') ? /(^|\s)@([^\s@]*(?: [^\s@]+){0,2})$/ : /(^|\s)@([^\s@]*)$/).exec(before);
    const sl = /^\/(\S*)$/.exec(before);
    const next: Pop | null = at && app.has('mentions') ? { kind: '@', from: c - at[2].length - 1, query: at[2] } : sl && (v?.commands.length || canPrompts || hasAddonSlash(app)) ? { kind: '/', from: 0, query: sl[1] } : null;
    if (!next) return closePop();
    if (pop && pop.kind === next.kind && pop.query === next.query && pop.from === next.from) return;
    pop = next;
    popAt = 0;
    if (next.kind === '/') {
      void loadPrompts(app);
      primeAddonSlash(app);
      popItems = slashItems(next.query);
    } else {
      // Files from the engine, the newest question only; never on the keystroke itself.
      clearTimeout(findT);
      const n = ++asked;
      const q = next.query;
      findT = setTimeout(async () => {
        const words = q.includes(' ');
        const paths = words ? [] : await findFiles(app, id ? { threadId: id } : app.newThread?.projectId ? { projectId: app.newThread.projectId } : {}, q);
        if (n !== asked || !pop || pop.kind !== '@') return;
        const bots = id && !words ? await botItems(app, q) : [];
        const files = paths.map((p): PopItem => ({ key: p, label: p, kind: 'file' }));
        // r20-mentions: in groups, Threads, Bots, Models, Projects, then the folder's files.
        popItems = app.has('mentions-typed') ? [...threadItems(app, id, q), ...bots, ...modelItems(app, id, q), ...projectItems(app, id, q), ...files] : [...bots, ...threadItems(app, id, q), ...files];
        popAt = 0;
      }, 60);
    }
  }
  function slashItems(q: string): PopItem[] {
    const l = q.toLowerCase();
    const inProject = app.has('memory') && !!app.project(app.shells.get(id ?? '')?.projectId);
    const cmds = (v?.commands ?? []).filter((c) => c.name.toLowerCase().includes(l) && (c.name !== 'remember' || c.source !== 'lumen' || inProject)).map((c): PopItem => ({ key: 'c:' + c.name, label: '/' + c.name, detail: c.description, kind: c.source === 'lumen' ? 'lumen' : 'cmd' }));
    const ps = (app.prompts ?? []).filter((p) => p.name.toLowerCase().includes(l) || p.text.toLowerCase().includes(l)).map((p): PopItem => ({ key: 'p:' + p.id, label: p.name, detail: p.text.slice(0, 240), kind: 'prompt' }));
    return [...cmds, ...addonSlashItems(app, l, (v?.commands ?? []).map((c) => c.name)), ...ps];
  }
  $effect(() => {
    // Saved prompts that arrive while "/" is open join its list.
    void app.prompts;
    if (pop?.kind === '/') popItems = slashItems(pop.query);
  });
  function closePop() {
    pop = null;
    popItems = [];
    clearTimeout(findT);
  }
  function choose(it: PopItem) {
    const p = pop;
    if (!p || !ta) return;
    // One of Lumen's own commands runs now (its method, through its dialog where it asks first); what was typed for it
    // goes.
    if (!question && it.kind === 'lumen' && id && lumenCommand(app, id, it.label.slice(1))) {
      text = text.slice(0, p.from) + text.slice(ta.selectionStart ?? text.length);
      keepText();
      closePop();
      return;
    }
    const c = ta.selectionStart ?? text.length;
    let put = '';
    if (it.kind === 'file') {
      put = '@' + it.key + ' ';
      const paths = pickedFiles.box === dkey ? pickedFiles.paths : [];
      pickedFiles = { box: dkey, paths: [...new Set([...paths, it.key])] };
    } else if (it.kind === 'thread') put = mentionPut(dkey, it);
    else if (it.kind === 'model' || it.kind === 'project') put = kindPut(dkey, it);
    else if (it.key.startsWith('a:') || it.key.startsWith('at:')) put = addonPut(app, id, it) ?? '';
    else if (it.kind === 'prompt') put = app.prompts?.find((x) => 'p:' + x.id === it.key)?.text ?? '';
    else put = it.label + ' ';
    if (it.kind === 'prompt') return insertPrompt(put, p.from, c);
    text = text.slice(0, p.from) + put + text.slice(c);
    keepText();
    closePop();
    const caret = p.from + put.length;
    void tick().then(() => {
      ta?.focus({ preventScroll: true });
      ta?.setSelectionRange(caret, caret);
    });
  }
  let previewPrompt = $state.raw<{ value:string; key:string; original:string; start:number; end:number }>();
  function insertPrompt(value: string, start = ta?.selectionStart ?? text.length, end = start) {
    if (value.length > 240) {
      closePop();
      previewPrompt = { value, start, end, key:dkey, original:text };
      return;
    }
    putPrompt(value, start, end);
  }
  function putPrompt(value: string, start = ta?.selectionStart ?? text.length, end = start) {
    const t = value.replace(/\r\n?/g, '\n');
    updateDraft(text.slice(0, start) + t + text.slice(end), ...promptRange(t, start));
  }
  function insert(t: string) {
    const c = ta?.selectionStart ?? text.length;
    text = text.slice(0, c) + t + text.slice(c);
    keepText();
    void tick().then(() => {
      ta?.focus({ preventScroll: true });
      ta?.setSelectionRange(c + t.length, c + t.length);
    });
  }

  function grow() {
    if (!ta) return;
    if (touch && !resting && ta.closest('.ph') && CSS.supports('field-sizing', 'content')) {
      ta.style.removeProperty('height');
      return;
    }
    // Measuring at the initial height must not expand the transcript even for one layout:
    // browsers clamp its scroll position immediately, before ResizeObserver runs.
    const field = ta.parentElement;
    if (field) field.style.height = `${field.getBoundingClientRect().height}px`;
    ta.style.height = 'auto';
    ta.style.height = `${ta.scrollHeight}px`;
    if (field) field.style.removeProperty('height');
  }
  function keepText() {
    if (team) { team.draft = text; return; }
    if (!id && app.newThread) app.newThread.text = text;
    else v?.composer.edit(text);
  }
  function onInput(event?: Event) {
    checkCaret();
    undo();
    back = -1;
    if (event instanceof CustomEvent && event.detail === 'dictation') {
      closePop();
      if (ta) text = ta.value;
      if (id && !team) v?.composer.edit(text, false, true);
      else keepText();
      return;
    }
    keepText();
    readPop();
  }
  // A thread named with "@" goes as its link (newthread/mention-threads.ts), which the engine reads; what stays in the
  // box reads as words again.
  // Round 26 (lane composer, Sam's 54: "spam start thread / new thread creates a lot of threads"): one press sends once.
  // While a send (or New thread's start) is on its way, more presses of Send or Start and more Enters do nothing; Send
  // shows it by the look it has while it can't send (aria-disabled).
  type SendMode = 'auto' | 'queue' | 'steer' | 'new';
  // Leave the actual draft intact until the deadline. A different destination, pending
  // question, attachment set, or edit invalidates the intent instead of retargeting it.
  let pending = $state.raw<{ snapshot: string; cancel: () => void }>();
  const reply = $derived(!team && !side && !app.guest && !asking && !question ? v?.composer.reply : undefined);
  let failedReply: number | undefined;
  let openedDraft: typeof v;
  $effect(() => {
    if (team || !v?.loaded || side || app.guest || sending) return;
    const draftReply = v.composer.reply;
    if (openedDraft !== v) {
      openedDraft = v;
      if (draftReply) restoreReplyFiles(wk, v.id, draftReply);
    }
    saveReplyFiles(v.id, draftReply, draftReply ? drafts.flatMap(d => d.attachment ?? []) : []);
  });
  // Do not send a reply without a file the person meant to include. A file on its
  // own also counts as a reply; the engine requires a nonempty message before the quote.
  const failedUpload = $derived((!!reply || !!question) && drafts.some(d => !!d.error));
  const fileOnly = $derived((!!reply || !!question) && !text.trim() && ready.length > 0);
  const replyBody = $derived(fileOnly ? drafts.filter(d => d.attachment).map(d => 'Attached: ' + d.name).join('\n') : text);
  const sendDisabled = $derived(!replyBody.trim() || uploading || failedUpload);
  const suggestion = $derived(!team && !reply && options.predict && !side && id && !working && !off && !app.guest
    && !drafts.length && v && !v.pending.length ? predictions(v.entries, options.aiPredict ? v.suggestion : undefined) : undefined);
  let dictating = $state(false);
  let atEnd = $state(true);
  function checkCaret() {
    atEnd = !!ta && ta.selectionStart === ta.value.length && ta.selectionEnd === ta.value.length;
  }
  const suggestionKey = $derived(id + ':' + suggestion?.id);
  const completion = $derived(suggestion && !dictating && atEnd && !pop && !pending
    && !composing && !sending ? suggestion.suffix(text) : '');
  const predictionKey = $derived(completion ? suggestionKey + ':' + text : '');
  let tail = $state<HTMLSpanElement>();
  let fitted = $state('');
  const ghost = $derived(completion && dismissed !== predictionKey ? fitted : '');
  // Measure outside the textarea. A prediction must never grow the field, move
  // the caret, or accept more than the user can see.
  $effect(() => {
    const field = ta, suffix = tail, mirror = suffix?.parentElement;
    const preferred = completion;
    if (!field || !suffix || !mirror || !preferred) { fitted = ''; return; }
    const local = options.aiPredict ? suggestion?.suffix(text, false) : undefined;
    void text;
    const measure = () => {
      mirrorField(field, mirror);
      // A longer provider suggestion may not fit a phone. Try the local alternative
      // in the same mirror and only accept the suffix we actually displayed.
      const fits = (candidate: string) => {
        suffix.textContent = candidate;
        return !field.scrollTop && !field.scrollLeft && mirror.scrollHeight <= field.clientHeight + 1
          && mirror.scrollWidth <= field.clientWidth + 1;
      };
      fitted = fits(preferred) ? preferred : local && local !== preferred && fits(local) ? local : '';
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(field);
    const theme = new MutationObserver(measure);
    theme.observe(document.documentElement, { attributes: true, attributeFilter: ['data-look', 'data-mode', 'data-theme', 'style', 'class'] });
    field.addEventListener('scroll', measure);
    return () => {
      observer.disconnect();
      theme.disconnect();
      field.removeEventListener('scroll', measure);
    };
  });
  function acceptPrediction() {
    if (!ghost || !ta || ta.value !== text || ta.selectionStart !== text.length || ta.selectionEnd !== text.length) return;
    if (id) app.analytics?.action(app.shells.get(id))?.('suggestion');
    const value = text + ghost;
    updateDraft(value, value.length);
  }
  function fieldClick(e: MouseEvent) {
    const shown = ghost;
    checkCaret();
    if ((touch || (e instanceof PointerEvent && e.pointerType === 'touch')) && shown && tail && e.detail && Array.from(tail.getClientRects()).some(r =>
      e.clientX >= r.left && e.clientX <= r.right && e.clientY >= r.top && e.clientY <= r.bottom)) {
      acceptPrediction();
      return;
    }
    readPop();
  }
  let remaining = $state(5);
  $effect(() => {
    if (!pending) return;
    const deadline = Date.now() + 5000;
    const timer = setInterval(() => { remaining = Math.max(1, Math.ceil((deadline - Date.now()) / 1000)); }, 1000);
    return () => clearInterval(timer);
  });
  const intent = $derived(pending || options.undo ? JSON.stringify([
    dkey, text, reply, agentId, modelId, effort, access, nt?.projectId, nt?.machineId, nt?.worktree, s?.projectId,
    app.guest != null, app.newOpen, app.sel, app.settingsTab, off, asking?.id, question?.id, answerPage, tell, !!promptOffer(app).link,
    drafts.map(d => [d.key, d.attachment?.id, d.error])
  ]) : '');
  function undo() {
    pending?.cancel();
    pending = undefined;
  }
  onDestroy(undo);
  $effect(() => {
    if (pending && (intent !== pending.snapshot || composing || !options.undo)) undo();
  });
  function send(how: SendMode = 'auto', advance = false) {
    if (pending || sending || composing || promptOffer(app).link || app.guest || (!id && app.creating) || uploading || off) return;
    if (failedUpload) return app.warn('Remove or retry the failed attachment before sending.');
    if (!replyBody.trim()) {
      if (!id) app.warn(W.needsText);
      return;
    }
    if (team) {
      const current = team, original = text;
      sending = true;
      void current.submit(original).then(ok => {
        if (ok && current === team && text === original) { text = ''; keepText(); }
      }).finally(() => sending = false);
      return;
    }
    if (!options.undo) return void dispatch(how, advance);
    closePop();
    const snapshot = intent;
    const cancel = sendWindow(() => {
      if (pending?.cancel !== cancel) return;
      const valid = intent === snapshot && ta?.isConnected && ta.value === text;
      undo();
      if (valid) void dispatch(how, advance);
    });
    remaining = 5;
    pending = { snapshot, cancel };
  }
  async function dispatch(how: SendMode, advance: boolean) {
    if (sending || composing || app.guest || (!id && app.creating) || uploading || failedUpload || off) return;
    const thread = id, key = nkey, answerId = asking?.id ?? question?.id;
    sending = true;
    // A send can also come from the menu, undo countdown, IME or a shortcut.
    // Pin at dispatch, before clearing this composer changes the available room.
    if (working) ta?.dispatchEvent(new CustomEvent('lumen-live-send', { bubbles: true }));
    try {
      if (how === 'new') return await newWith();
      const ok = await sendText(how);
      if (!thread && app.newThread && app.newKey === key) app.newThread.text = unlinkMentions(app.newThread.text);
      if (advance && thread && !side) {
        // A multi-part question may only have advanced one page.
        const answer = app.answers.get(thread);
        const accepted = !answerId || (answer?.pending?.id === answerId && !answer.waits);
        const next = moveOn(ok === true && accepted, thread, app.sel, !!text || !!drafts.length || !!away || !!waits.length ||
          app.newOpen || !!app.settingsTab || !ta?.isConnected, current => app.nextNeed(current));
        if (next) goNext(app, next);
      }
    } finally {
      sending = false;
    }
  }
  async function sendText(how: 'auto' | 'queue' | 'steer') {
    const original = text;
    let sent = fileOnly ? replyBody : linkMentions(dkey, original);
    const t = sent.trim();
    if (!id && !t && !uploading) return void app.warn(W.needsText);
    if (!t || uploading || (id && off)) return;
    if (!id) {
      if (app.newThread) {
        app.newThread.text = t;
        keep(app.newThread);
      }
      // r20-mentions: a new thread's first message always goes to its agent; the models it names are helpers beside it.
      await app.create(mentionsIn(dkey, t), ready);
      if (!app.newThread || app.newKey !== nkey) {
        clearDrafts(app, dkey);
        clearKinds(dkey);
      }
      return;
    }
    const draft = v?.composer;
    if (!draft) return;
    const thread = id, key = dkey, atts = ready;
    const steerNow = how === 'steer' && tell;
    // A history lookup may have put words in the box without editing the saved draft.
    function clearBox() {
      text = '';
      closePop();
    }
    // Side chats send their own words and files without running the parent thread's commands.
    if (side) {
      const shell = side.shell;
      const ms = mentionsIn(key, sent);
      clearBox();
      const ok = await draft.send(original, async () => {
        await tick();
        return steerNow ? steer(app, thread, t, atts, ms) : sideSend(app, shell, t, atts, ms);
      });
      if (ok) {
        clearDrafts(app, key, atts);
        clearKinds(key);
      }
      return;
    }
    // A bot mention or add-on lookup can outlive this composer. Never clear a newer edit.
    const before = draft.text;
    const pd = asking, answering = question, page = answerPage, quote = reply;
    // A lookup must never turn a message into an answer to a newly arrived request.
    const sameDestination = () => !app.guest && !off && id === thread && draft === v?.composer
      && pd?.id === asking?.id && answering?.id === question?.id && page === answerPage && !!ta?.isConnected;
    if (!answering && !quote && !atts.length && t.startsWith('@') && (await mentionBot(app, thread, t))) {
      if (draft.text === before) {
        if (id === thread && text === original) clearBox();
        draft.edit('', true);
      }
      return;
    }
    const rem = /^\/remember\s+([\s\S]+)$/.exec(t);
    if (!answering && !quote && rem && !atts.length && app.has('memory') && app.project(app.shells.get(thread)?.projectId)) {
      clearBox();
      draft.edit('', true);
      void remember(app, thread, rem[1].trim());
      return;
    }
    const cmd = /^\/([a-z]+)$/.exec(t)?.[1];
    if (!answering && !quote && cmd && !atts.length && v?.commands.some((c) => c.source === 'lumen' && c.name === cmd) && lumenCommand(app, thread, cmd)) {
      clearBox();
      draft.edit('', true);
      return;
    }
    const ax = !answering && !quote && t.startsWith('/') ? await addonExpand(app, thread, t, (v?.commands ?? []).map((c) => c.name)) : null;
    if (ax === false) return;
    if (ax) sent = ax;
    if (!sameDestination() || quote !== reply) return;
    const ms = answering ? [] : mentionsIn(key, sent);
    if (quote) sent = withReply(sent.trim(), quote);
    const submit = async () => {
      await tick();
      if (!sameDestination()) return false;
      if (pd) return answerWithWords(app, thread, pd, sent.trim());
      if (answering?.type === 'question' && (atts.length || questionCard(answering).files?.flat().length || questionCard(answering).uploading)) {
        return sameDestination() && answerWithFiles(app,thread,answering,sent,atts);
      }
      if (answering) return app.sel === thread && app.answer(undefined, sent);
      if (steerNow) return steer(app, thread, sent.trim(), atts, ms);
      return atts.length ? sendWith(app, thread, sent.trim(), atts, ms) : app.send(thread, sent, ms);
    };
    const unchanged = draft.text === before && text === original;
    if (unchanged) clearBox();
    const ok = unchanged ? await draft.send(original, submit, !!pd || !!answering) : await submit();
    if (quote) {
      if (!ok && app.toast?.text === W.failedAction) failedReply = app.toast.n;
      if (ok) {
        if (app.toast && app.toast.n === failedReply) app.toast = null;
        failedReply = undefined;
        if (!draft.reply) saveReplyFiles(thread);
      }
    }
    // Answering a request keeps the attachments for the next message.
    if (ok && !pd) {
      clearDrafts(app, key, atts);
      clearKinds(key);
    }
    return ok;
  }
  async function sendAt(at: number) {
    if (!id || pending || sending || composing || app.guest || !v) return;
    const thread = id, key = dkey, atts = ready, original = text, draft = v.composer;
    const t = fileOnly ? replyBody : linkMentions(key, original).trim();
    const scheduled = withReply(t, reply);
    if (!t || uploading || failedUpload || off) return;
    sending = true;
    try {
      text = '';
      if (await draft.send(original, () => sendLater(app, thread, scheduled, at, atts, mentionsIn(key, t)))) {
        clearKinds(key);
        if (!draft.reply) saveReplyFiles(thread);
        later = false;
        clearDrafts(app, key, atts);
      }
    } finally {
      sending = false;
    }
  }
  function onKey(e: KeyboardEvent) {
    if (composing || e.isComposing || e.keyCode === 229) return;
    if (e.key === 'Enter' && e.repeat && !e.shiftKey && !touch) { e.preventDefault(); return; }
    if (e.key === 'Escape' && pending) {
      e.preventDefault();
      undo();
      return;
    }
    checkCaret();
    if (ghost && !pop && !e.shiftKey && !e.ctrlKey && !e.metaKey && !e.altKey && (e.key === 'Tab' || e.key === 'ArrowRight' || e.key === 'Escape')) {
      e.preventDefault();
      e.stopPropagation();
      if (e.key !== 'Escape') acceptPrediction();
      else dismissed = predictionKey;
      return;
    }
    if (pop && popItems.length) {
      if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
        e.preventDefault();
        popAt = (popAt + (e.key === 'ArrowDown' ? 1 : -1) + popItems.length) % popItems.length;
        return;
      }
      if ((e.key === 'Enter' && !e.shiftKey && !e.isComposing) || e.key === 'Tab') {
        e.preventDefault();
        choose(popItems[popAt]);
        return;
      }
    }
    if (pop && e.key === 'Escape') {
      e.preventDefault();
      closePop();
      return;
    }
    // Round 26 (lane composer, Sam's 55: "keyboard enter should Newline, it even shows Newline instead of send on
    // swiftkey"): on a phone and the Fold the keyboard's Enter is a new line, in a thread's box and New thread's; the
    // send key sends. With the "@" or "/" list open Enter still takes its row (above). Ctrl Enter (⌘ Enter) from a real
    // keyboard still sends. A computer is as it was.
    if (touch && e.key === 'Enter' && !e.ctrlKey && !e.metaKey) return;
    // Round 25 (lane draft, the drawing's "↵ starts it"): New thread is a thread's box, so Enter starts it, Shift Enter
    // is a new line, and Ctrl Enter (⌘Enter on a Mac) starts it too.
    if (big && e.key === 'Enter' && !e.isComposing) {
      if (e.shiftKey) return;
      e.preventDefault();
      void send();
      return;
    }
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      // r17-steer: ⌘↵ (Ctrl ↵) is the steer key: into the working reply now. Plain ↵ queues it while it works.
      const modified = app.os === 'mac' ? e.metaKey : e.ctrlKey;
      // The steer shortcut belongs to this reply, even with another thread in Needs you.
      void send(tell && modified ? 'steer' : 'auto', modified && !tell && !e.altKey && !side);
      return;
    }
    // THREAD-41: ↑ in an empty box (or one still showing an earlier prompt, untouched) takes the one before; ↓ the one
    // after, then back to an empty box. Once a word is typed the arrows move in the text again (as Lumen).
    if (!team && (e.key === 'ArrowUp' || e.key === 'ArrowDown') && id && !big && !e.shiftKey && !e.altKey && !e.metaKey && !e.ctrlKey && ta) {
      const list = earlier(app, id);
      const shown = back >= 0 ? list[back] : undefined;
      if (text && text !== shown) return;
      const next = back + (e.key === 'ArrowUp' ? 1 : -1);
      if (next >= list.length || (next < 0 && back < 0)) return;
      e.preventDefault();
      back = next;
      text = next < 0 ? '' : list[next];
      void tick().then(() => {
        ta?.setSelectionRange(text.length, text.length);
      });
    }
  }
  /** New thread's Start key. */
  export function submit() {
    void send();
  }
  /** "Files" under New thread's field: an "@" at the caret, which lists the project's files as typing goes on. */
  function atFiles() {
    if (!ta) return;
    const c = ta.selectionStart ?? text.length;
    const put = (c > 0 && !/\s/.test(text[c - 1]) ? ' ' : '') + '@';
    text = text.slice(0, c) + put + text.slice(c);
    void tick().then(() => {
      ta?.focus({ preventScroll: true });
      ta?.setSelectionRange(c + put.length, c + put.length);
      readPop();
      if (app.newThread) app.newThread.text = text;
    });
  }
  function focusField(e: PointerEvent) {
    if ((e.target as HTMLElement).closest('button, textarea, input, .draft-view, [role=menu], [role=listbox]')) return;
    e.preventDefault();
    ta?.focus({ preventScroll: true });
  }

  // ---------- files and pictures ----------
  // In a computer's app, files are picked and dropped by their paths (the shell's picker and the window's drop), and
  // the engine reads them; elsewhere the page's own file input and drop read them in pieces.
  function pickFiles() {
    const s = knownShell;
    if (!s?.byPath) return fileIn?.click();
    void s.pickFiles().then((paths) => paths.length && canAttach && attachPaths(app, dkey, paths));
  }
  $effect(() => {
    const s = knownShell;
    if (!s?.byPath) return;
    return s.onFileDrop(
      (paths) => {
        // Round 26 (20): with a side chat's box beside the thread's, a drop goes to the one being written in.
        const inSide = !!document.activeElement?.closest('.sdbox');
        if (canAttach && ta?.isConnected && (side ? document.activeElement === ta : !inSide)) attachPaths(app, dkey, paths);
      },
      (on) => (dragging = on && canAttach),
    );
  });
  function files(list: FileList | File[] | null | undefined) {
    if (team) return;
    if (!list || !canAttach) return;
    attach(app, dkey, Array.from(list));
  }
  let pastedPr = $state<{url:string;thread:string;title:string;head:string;status:string}>();
  let prRequest = 0;
  async function previewPull(url:string) {
    const req = ++prRequest, thread = id;
    pastedPr = undefined;
    if (!thread || !app.has('gh-look') || !url.startsWith('https://github.com/')) return;
    try {
      const {readGh} = await import('./git/gh-url');
      const at = readGh(url);
      if (at?.k !== 'pr' || !at.n || thread !== id || req !== prRequest) return;
      const {pr} = await app.engine.call('gh.pr',{repo:at.repo,number:at.n});
      if (thread === id && req === prRequest && text.includes(url))
        pastedPr = {url,thread,title:pr.title,head:pr.head,status:pr.state};
    } catch { /* A paste remains usable when the repository can't be read. */ }
  }
  $effect(() => { if (pastedPr && (pastedPr.thread !== id || !text.includes(pastedPr.url))) pastedPr = undefined; });
  function onPaste(e: ClipboardEvent) {
    const f = e.clipboardData?.files;
    if (f?.length && canAttach) {
      e.preventDefault();
      files(f);
      return;
    }
    // THREAD-40: a very long paste goes as a text file, not into the message.
    const t = e.clipboardData?.getData('text/plain') ?? '';
    if (!side && !composing && t.length < 2048) void previewPull(t.trim());
    if (!side && !composing && readPrompt(t.trim())) {
      e.preventDefault();
      undo();
      offerPrompt(app, t.trim());
      return;
    }
    if (canAttach && t.length >= LONG_PASTE / 4) {
      const file = pastedFile(t);
      if (file) {
        e.preventDefault();
        files([file]);
        app.say(WT9.pastedAsFile(Math.round(file.size / 1024)), undefined, true);
      }
    }
  }
  /** THREAD-45: these words as the first message of a new thread on the same project and agent. */
  async function newWith() {
    if (!id || !text.trim() || uploading) return;
    // Taken now: once the new thread is open this box is gone, and its props with it.
    if (reply) return app.say('Remove the reply before sending in a new thread.');
    const at = id,
      key = dkey,
      atts = ready;
    const original = text;
    text = '';
    if (await v?.composer.send(original, () => sendInNew(app, at, original.trim(), atts))) {
      clearDrafts(app, key, atts);
    }
  }
  function onDrop(e: DragEvent) {
    dragging = false;
    if (!e.dataTransfer?.files.length || !canAttach) return;
    e.preventDefault();
    files(e.dataTransfer.files);
  }
  function onDrag(e: DragEvent) {
    if (!canAttach || !e.dataTransfer?.types.includes('Files')) return;
    e.preventDefault();
    dragging = e.type !== 'dragleave';
  }
  // The send key's menu: a long press on a touch screen opens it and sends nothing; a right-click opens it alone.
  let sendOptions = $state(false);
  function openSendOptions(event: KeyboardEvent & { currentTarget: HTMLButtonElement }) {
    if (event.key !== 'ContextMenu' && !(event.shiftKey && event.key === 'F10')) return;
    event.preventDefault();
    event.stopPropagation();
    if (event.repeat || sendOptions) return;
    const button = event.currentTarget;
    const rect = button.getBoundingClientRect();
    button.dispatchEvent(new MouseEvent('contextmenu', {
      bubbles: true, cancelable: true, clientX: rect.right, clientY: rect.top,
    }));
  }
  let pressing = false,
    swallow = false;
  const sendKey = (e: MouseEvent) => {
    if (swallow) {
      swallow = false;
      return e.preventDefault();
    }
    void send();
  };
  // p16: why the other agents are off, in the menu's own words: what this one does now, and when another can take over.
  const lockedWhy = $derived(id && working && !side ? `${WE.doing(name, doingNow(app, id).kind)}. ${WT9.lockedTail}` : '');
  const lit = $derived(!!text.trim() || ready.length > 0);
  // p1: on a phone and the Fold the one key is Stop while the box is empty and the agent works, Send otherwise.
  // Round 26 (33): never while the computer is away, where Stop could only wait.
  const canStop = $derived(working && !!id && !away);
  const oneStop = $derived(touch && canStop && !lit);
  const stopIt = () => (side ? void app.engine.threadStop({ id: id! }).catch((e) => app.fail(e)) : void app.stop(id));
  // Round 26 (33): what waits in the outbox for this thread, counted in one line above the box (offline/WaitLine).
  const waits = $derived(!team && id && !big && !side ? waitingFor(app, id) : []);
  // Round 14: how full the context is, said on Send's tooltip and to a screen reader (the ring itself has no words).
  const supportedCompact = $derived(personalControls && !side && id ? threadContext(app, s) : undefined);
  let checkedAt = $state(Date.now());
  // The app clock sleeps between turns. Wake once at the idle boundary, and
  // recheck on resume in case the phone suspended the timer.
  $effect(() => {
    if (!supportedCompact || !s?.context || s.run !== 'idle') return;
    const due = s.updatedAt + idleMs;
    const check = () => { checkedAt = Date.now(); };
    check();
    const delay = due - Date.now();
    const timer = delay > 0 ? setTimeout(check, Math.min(delay + 1, 2_147_483_647)) : undefined;
    window.addEventListener('focus', check);
    document.addEventListener('visibilitychange', check);
    return () => {
      clearTimeout(timer);
      window.removeEventListener('focus', check);
      document.removeEventListener('visibilitychange', check);
    };
  });
  const keptContext = app.keptContext;
  const compactAgent = $derived(s && supportedCompact && compactShortcut(s, checkedAt, keptContext.get(s.id)) ? supportedCompact : undefined);
  const keepContext = $derived(s && supportedCompact && idleChoice(s, checkedAt) && keptContext.get(s.id) !== s.updatedAt
    ? () => { if (s) keptContext.set(s.id, s.updatedAt); } : undefined);
  const resting = $derived(!text && !drafts.length && !reply && !pending && !composing && !dictating && !question && !asking && !addonAsks && !compactAgent);
  // Capture where the mounted controls were before flex wraps onto two lines.
  // Read in-flight positions before cancelling, so rapid deletion reverses smoothly.
  let morph: Animation[] = [];
  $effect(() => () => morph.forEach(a => a.cancel()));
  $effect.pre(() => {
    const compact = resting;
    const node = ta?.closest<HTMLElement>('.comp');
    if (!node || node.classList.contains('rest41') === compact) return;
    const before = node.getBoundingClientRect();
    const radius = Math.min(before.height / 2, parseFloat(getComputedStyle(node).borderTopLeftRadius));
    const controls = Array.from(node.querySelectorAll<HTMLElement>('.draft-field,.catt,.cend,.agm'));
    const starts = controls.map(el => el.getBoundingClientRect());
    morph.forEach(a => a.cancel());
    morph = [];
    let disposed = false;
    void tick().then(() => {
      if (disposed || !node.isConnected) return;
      grow();
      if (!effects.moves || !before.height || matchMedia('(prefers-reduced-motion: reduce)').matches) return;
      const after = node.getBoundingClientRect();
      if (!after.height) return;
      if (document.documentElement.dataset.lookMotion === 'dissolve') {
        morph.push(node.animate([{opacity:0.85},{opacity:1}], {duration:120}));
        return;
      }
      const ends = controls.map(el => el.getBoundingClientRect());
      const timing = {duration: compact ? 200 : 245, easing: 'cubic-bezier(.22,.75,.22,1)'};
      // The touch dictation strip sits above the composer. Translating its
      // parent makes the send controls its containing block for one frame.
      const strip = node.querySelector('.vdstrip');
      const frame = (height: number, r: number) => ({
        height: height+'px', minHeight: '0px', borderRadius: r+'px', overflow: strip ? 'visible' : 'clip', boxSizing: 'border-box',
      });
      const endRadius = Math.min(after.height / 2, parseFloat(getComputedStyle(node).borderTopLeftRadius));
      morph.push(node.animate([frame(before.height,radius),frame(after.height,endRadius)],timing));
      controls.forEach((el,i) => {
        const start = starts[i], end = ends[i];
        if (!start.width || !end.width || (strip && el.contains(strip))) return;
        const dx = start.left - before.left - (end.left - after.left);
        const dy = start.top - before.top - (end.top - after.top);
        if (Math.abs(dx) > 80) {
          morph.push(el.animate([{opacity:0,translate:'0 6px'},{opacity:1,translate:'0 0'}],timing));
        } else {
          morph.push(el.animate([{translate:dx+'px '+dy+'px'},{translate:'0 0'}],timing));
        }
      });
      if (!compact) for (const el of node.querySelectorAll(nt ? '.fast-key' : '.mdlt,.accm,.fast-key,.sendr')) {
        morph.push(el.animate([{opacity:0,translate:'0 5px'},{opacity:1,translate:'0 0'}],timing));
      }
    });
    return () => { disposed = true; };
  });
  $effect(() => {
    if (!s || !supportedCompact) return;
    observeIdle(app,s.id, text || drafts.length ? true : false);
  });
  const ctx = $derived(personalControls && id ? contextWords(app.shells.get(id)) : '');
  const destination = $derived(s?.title || (id ? name : app.project(nt?.projectId)?.name || W.noProject));
  const multiPane = $derived(!!side || (!!id && split.ids.includes(id)));
  const sendLabel = $derived(away ? WC26.sendWhenBack(away.name) : question ? 'Send answer' : multiPane ? W.send + ' · ' + destination : W.send);
  const ctxId = $derived(`cctx-${dkey}`);
  /** Round 14: the toolbar's width on the beam's host, where the beam is cut round it; written only when it changes. */
  function cutBeam(node: HTMLElement) {
    if (typeof ResizeObserver === 'undefined') return;
    let last = -1;
    const ro = new ResizeObserver(() => {
      const host = node.closest('.comp')?.parentElement;
      const w = Math.ceil(node.offsetWidth);
      if (!host || w === last) return;
      last = w;
      host.style.setProperty('--ctbw', `${w}px`);
    });
    ro.observe(node);
    return { destroy: () => ro.disconnect() };
  }
</script>

<!-- Round 26, at the merge (lane thread's 11): while another thread needs her, one line above the box names it. -->
{#if !team && id && !big}<NextLine {id} />{/if}
{#if personalControls && limits?.resetTickets && showReset}
  <ResetTickets usage={limits} inline />
{/if}
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="comp ftb inrow" class:rest41={resting} class:new41={!!nt} class:sdcomp={!!side} class:pc={!touch} class:drop={dragging} class:lit class:kbf onfocusin={(e) => (kbf = (e.target as HTMLElement).tagName === 'TEXTAREA' && byKey())} onfocusout={() => (kbf = false)} onpointerdown={focusField} ondragover={onDrag} ondragenter={onDrag} ondragleave={onDrag} ondrop={onDrop} role="group" aria-label={team ? placeholder : big ? W.whatShouldItDo : W.message(name)}>
  <!-- Round 14: everything inside one wrapper; the toolbar's band is placed from it. The box that draws the border is
       no layer of its own any more (its size query moved to the toolbar's band), so the toolbar can be drawn over the
       beam that goes round that border. -->
  <div class="cin">
  {#if nt}<Locations />{/if}
  {#if !team && id && !big && !side}<ComposerPet {id} {text} />{/if}
  {#if pop && (popItems.length || pop.kind === '/')}
    <ComposerPop keyboard={!touch} project={app.project(s?.projectId ?? nt?.projectId)?.name} base={popBase} items={popItems} at={popAt} kind={pop.kind} onPick={choose} onHover={(i) => (popAt = i)} />
  {/if}
  {#if pastedPr && pastedPr.thread === id && text.includes(pastedPr.url)}
    <div class="pr39" role="status"><Icon name="git-pull-request" size={15}/><span class="ell">{pastedPr.title} · {pastedPr.head}</span><small>{pastedPr.status}</small></div>
  {/if}
  {#if reply && id}
    {#key reply}
      <InlineQuote {reply} threadId={id} remove={() => { undo(); v?.composer.setReply(); ta?.focus({ preventScroll: true }); }} />
    {/key}
  {/if}
  {#if question}
    <label class="answer-label" for={popBase + '-field'}>Answer{#if question.more?.length} {(answerPage ?? 0) + 1} of {question.more.length + 1}{/if}{#if drafts.length} · Files included in this answer{/if}</label>
  {/if}
  {#if drafts.length}
    <DraftChips destination={question ? 'Answer · ' + destination : asking ? 'Next message · ' + destination : destination} {drafts} {dkey} thread={id} {ta} {text} {composing} reference={(file) => insert('@' + file + ' ')} change={(value) => { text = value; onInput(); }} />
  {/if}
  {#if kinds.length}
    <!-- r20-mentions: what each model or project named here does, and the one rule for a message that names a model. -->
    <div class="mnr" role="note" aria-label={WMN.chipsLabel}>
      {#each kinds as m (m.kind + ':' + (m.label ?? ''))}<span class="mnt mnk" data-mention={m.kind}><Icon name={m.kind === 'model' ? 'users' : 'folder'} size={12} /><span class="bidi">{chipWords(app, id, m)}</span></span>{/each}
      {#if kinds.some((m) => m.kind === 'model')}<span class="mnq">{id && forHelpersOnly(text.trim(), kinds) ? WMN.helpersOnly : WMN.helpersToo}</span>{/if}
    </div>
  {/if}
  {#if pending}
    <div class="pending-send" role="status">
      <span aria-live="off">Sending in {remaining} {remaining === 1 ? 'second' : 'seconds'}</span>
      <button class="lk k" onclick={() => { undo(); ta?.focus({ preventScroll: true }); }}>Undo send</button>
    </div>
  {/if}
  <div class="draft-field">
  {#if text && !composing}
    <DraftPreview {ta} {text} {drafts} {dkey} id={side ? undefined : id} files={pickedFiles.box === dkey ? pickedFiles.paths : []} update={updateDraft} />
  {/if}
  {#if completion}
    <div class="prediction" aria-hidden="true" class:visible={!!ghost}><span class="typed">{text}</span><span class="continuation" bind:this={tail}></span></div>
  {/if}
  {#if ghost}<span class="sr" id={popBase + '-suggest'}>{ghost} · {touch ? 'Tap the suggestion to accept' : 'Tab to accept, Escape to dismiss'}</span>{/if}
  <textarea id={popBase + '-field'} oncompositionstart={() => { composing = true; undo(); closePop(); }} oncompositionend={() => { composing = false; readPop(); }} bind:this={ta} bind:value={text} rows={resting ? 1 : touch ? 2 : 1} enterkeyhint={touch ? 'enter' : undefined} class:predicting={!!ghost} {placeholder} aria-label={question ? undefined : placeholder} aria-describedby={[ghost && popBase + '-suggest', hints && whenWorking && popBase + '-timing'].filter(Boolean).join(' ') || undefined} aria-autocomplete={ghost ? 'inline' : app.has('mentions') || app.has('prompts') ? 'list' : undefined} aria-controls={popRefs(popBase, pop, popItems, popAt).controls} aria-activedescendant={popRefs(popBase, pop, popItems, popAt).active} oninput={onInput} onkeydown={onKey} onkeyup={(e) => (e.key === 'ArrowLeft' || e.key === 'ArrowRight' || e.key === 'Home' || e.key === 'End') && readPop()} onselectionchange={checkCaret} onselect={checkCaret} onclick={fieldClick} onblur={() => setTimeout(() => document.activeElement !== ta && closePop(), 150)} onpaste={onPaste}></textarea>
  </div>
    <!-- Desktop shares the bottom row with the end controls. On touch they stay
         beside the draft. Tab order is draft, settings, then Stop and Send. -->
    <div class="ctbw" use:previewHold={previewShortcut}><div class="cr ctb" role="toolbar" aria-label={WC14.toolbar} use:fitRow use:cutBeam>
        <Menu label={canAttach ? (question ? 'Attach files to answer' : WW.attach) : canPrompts ? WW.prompts : "Composer"} tip={canAttach ? WW.attachTip : canPrompts ? WW.prompts : "Composer"} cls="ib catt k" align="start" bind:open={plusOpen} popCls={pagePrefs ? (historyOpen ? 'pv-menu pv-history' : 'pv-menu') : ''}>
          {#snippet button()}<Icon name="plus" />{#if unseen}<span aria-label="New preview" class="pv-new"></span>{/if}{/snippet}
          {#if !team && (id || app.newThread) && !side && teamViews && canOpenTeams(app) && (!id || app.machine(s?.machineId)?.self) && !app.isBot(agentId)}
            <DropdownMenu.Item class="pi" onSelect={() => openTeams(app, id ?? NEW_TEAMS)}><Icon name="users" />{teamViews.menuLabel}</DropdownMenu.Item>
          {/if}
          {#if pagePrefs && id}
            <PreviewMenu {id} urls={pages} prefs={pagePrefs} bind:full={historyOpen} />
          {/if}
          {#if !historyOpen || !pagePrefs}
            {#if canAttach}
              <DropdownMenu.Item class="pi" onSelect={pickFiles}><Icon name="paperclip" />{question ? 'Attach to answer' : WW.attach}…</DropdownMenu.Item>
              {#if canCapture}
                <DropdownMenu.Item class="pi" onSelect={() => cameraIn?.click()}><Icon name="camera" />{WW.takePhoto}…</DropdownMenu.Item>
              {/if}
              <div class="mh">{WW.limits}</div>
            {/if}
            {#if canPrompts}
              {#if canAttach}<DropdownMenu.Separator class="sepr" />{/if}
              <PromptShortcuts onPrompt={insertPrompt} onManage={() => (managing = true)} />
            {/if}
            {#if nt?.projectId && app.has("mentions")}<DropdownMenu.Item class="pi" onSelect={atFiles}><Icon name="folder" />Files…</DropdownMenu.Item>{/if}
            <DropdownMenu.Item class="pi" onSelect={showTools}><Icon name="settings" />Composer &amp; prompt links…</DropdownMenu.Item>
          {/if}
        </Menu>
      {#if team?.agent && team.allowed && team.choice}
        {@const choice=team.choice}
        <ModelMenu agents agentId={choice.agentId} model={choice.model} effort={choice.effort} machineId={app.machines.find(m=>m.self)?.id}
          label={'Team agent · '+app.agentName(choice.agentId)} cls="mdl agm k" onCommit={h=>team?.choose(h)}
          onModel={model=>team?.choose({...choice,model})} onEffort={effort=>team?.choose({...choice,effort})}
          onAgent={agentId=>team?.choose({agentId})}>
          {#snippet button(h)}
            {@const selected=h??choice}
            <AgentPic agentId={selected.agentId} size={15}/>
            <span class="mdlt"><b class="agn">{app.agentName(selected.agentId)}</b>
              {#if selected.model}<span class="mdx"> · {app.modelName(selected.agentId,selected.model)??selected.model}</span>{/if}
            </span>
          {/snippet}
        </ModelMenu>
      {:else if personalControls && agentId && (id ? s : nt)}
        <!-- Round 15 (lane keys, r15-swap/5-effort-menu-plain.png): one key for the agent and its model, then effort as
             its own key (none where the model has no levels), then the access key as it was. -->
        <!-- Round 17 (lane compose, Sam's 05): effort back inside the one key, "Claude Code · Opus 5.5 · High", and in its
             one menu (ModelMenu's effort part); where the model has no levels the menu says so. -->
        <!-- Round 26 (20): a side thread keeps its agent (the engine refuses another), so its key lists the models. R29
             (137): a side chat's agent changes as a thread's does, where the engine says so. -->
        <ModelMenu align={nt ? 'start' : 'end'} {fastModels} onFast={toggleFast} agents={!side || (side.shell.sideOf?.kind === 'chat' && app.has('side-chats-kept'))} {agentId} machineId={s ? s.machineId : nt ? newThreadMachine(app) : undefined} model={modelId} {effort} locked={working && id ? lockedWhy : ''} label={WC.agentKey([name, modelWords(model, effortWord), fastOn && 'Fast'].filter(Boolean).join(' · '))} tip={W.agent} cls="mdl agm k" onAgent={chooseAgent} onWhy={onNewAgent} onModel={chooseModel} onEffort={(ef) => (id ? app.setEffort(id, ef) : setNew({ effort: ef || undefined }))} onCommit={id ? (h) => h.fast !== undefined ? void app.setFast(id, h.fast, h) : void commitPick(app, id, { agentId: agentId ?? '', model: modelId, effort }, h) : undefined}>
          <!-- Round 27 (lane picker, 73): while the picker holds another choice, the key says it (ringed). -->
          {#snippet button(h)}{@const k = h ? heldWords(app, h, effortName, false) : { agentId, name, model, effortWord }}{#if touch && (h?.fast ?? (!h && fastOn))}<span class="fast-agent"><AgentPic agentId={k.agentId} size={15} /><FastBadge /></span>{:else}<AgentPic agentId={k.agentId} size={15} />{/if}<span class="mdlt"><b class="agn">{k.name}</b>{#if k.model}<span class="mdx"><span class="dsep">{' · '}</span>{plainName(k.model)}</span>{/if}{#if k.effortWord}<span class="mdx mdeff">{' '}{k.effortWord}</span>{/if}</span><Daybreak model={h ? h.model : modelId} compact={touch} /><Icon name="chevron-down" size={13} class="chev" />{/snippet}
        </ModelMenu>
      {/if}
      {#if access && side && (side.shell.sideOf?.kind !== 'chat' || !app.has('side-access') || app.guest)}
        <span class="chip acck accm sdacc" role="note" data-tip={WC26.staysPlan}><AccessChip {access} /></span>
      {:else if personalControls && access && (id ? s : nt)}
        <!-- The access key in its level's colour and icon (POLISH.md 8, 48); its menu says what each level does (63). -->
        <AccessMenu {access} {agent} onPick={(a) => (id ? app.setAccess(id, a) : setNew({ access: a }))} />
      {/if}
      {#if personalControls && !touch && offer}
        <button type="button" class="fast-key k" aria-label="Fast mode" aria-pressed={fastOn}
          data-tip="Fast mode · Applies from the next turn. May cost more or use limits faster."
          onclick={() => offer && toggleFast(offer.id, !fastOn)}><Icon name="zap" size={14} /><span>Fast</span></button>
      {/if}
      {#if !touch && id && compactAgent}
        {#key id + '/' + compactAgent}<CompactMenu {id} agent={compactAgent} keep={keepContext} />{/key}
      {/if}
    </div></div>
    <!-- The box's own end: dictation where it is on, Stop while the agent works, and the round Send with the context
         ring round it (compose/ContextGauge.svelte). -->
    <div class="cend" class:withCompact={touch && !!compactAgent}>
      {#if touch && id && compactAgent}
        {#key id + '/' + compactAgent}<CompactMenu {id} agent={compactAgent} keep={keepContext} mobile />{/key}
      {/if}
      {#key dkey}<VoiceSlot part="dictate" field={ta} active={(value: boolean) => dictating = value} size={touch ? 'touch' : 'pc'} disabled={!!off || !!app.guest || sending || !!pending} />{/key}
      {#if canStop && (!touch || oneStop)}
        <span class="sendr">
          <button class="stop k" aria-label={W.stopAgent(name)} data-tip={W.stop} onclick={stopIt}><Icon name="square" size={12} fill /></button>
          {#if oneStop && id}<ContextGauge {id} />{/if}
        </span>
      {/if}
      {#if oneStop}
        <!-- p1: the box is empty, so its one key is Stop. -->
      {:else if !team && id && (app.has('send-later') || app.has('steer'))}
        <span class="sendr">
          <ContextMenu.Root onOpenChange={(o) => { sendOptions = o; if (o && pressing) swallow = true; }}>
            <ContextMenu.Trigger class="sendw">
              <button class="send k" class:later={!!away} aria-label={sendLabel} aria-describedby={ctx ? ctxId : undefined} aria-haspopup="menu" data-send-options aria-expanded={sendOptions} onkeydown={openSendOptions} data-tip={sendOptions || touch ? undefined : [sendLabel, WW.holdForMore, ctx, hints && whenWorking].filter(Boolean).join(' · ') + '|↵'} aria-disabled={sendDisabled || !!off || sending || !!pending} onpointerdown={(e) => { pressing = e.pointerType !== 'mouse'; swallow = false; }} onpointerup={() => setTimeout(() => (pressing = false), 0)} onpointercancel={() => (pressing = false)} onclick={sendKey}><Icon name={away ? 'clock' : 'arrow-up'} /></button>
            </ContextMenu.Trigger>
            <ContextMenu.Portal>
              <ContextMenu.Content class={byKey() ? 'pop still' : 'pop'} side="top" align="end" sideOffset={8} collisionPadding={8} loop>
                <div class="mh ell">{WW.sendMenu} · {destination}</div>
                {#if question || asking}
                  <ContextMenu.Item class="pi" disabled={sendDisabled} onSelect={() => send('auto')}><Icon name="send" />{question ? 'Send answer' : WT10.answers}</ContextMenu.Item>
                {:else if working && app.has('steer')}
                  <ContextMenu.Item class="pi" disabled={sendDisabled || !tell} onSelect={() => send('steer')}><Icon name="send" />{WW.sendNow}<span class="sp"></span>{#if tell && !touch}<span class="mq">{app.os === 'mac' ? '⌘↵' : 'Ctrl ↵'}</span>{/if}</ContextMenu.Item>
                  <ContextMenu.Item class="pi" disabled={sendDisabled} onSelect={() => send('queue')}><Icon name="list-checks" />{WW.queueIt}</ContextMenu.Item>
                {:else}
                  <ContextMenu.Item class="pi" disabled={sendDisabled} onSelect={() => send('auto')}><Icon name="send" />{W.send}</ContextMenu.Item>
                {/if}
                {#if app.has('send-later')}
                  <ContextMenu.Item class="pi" disabled={sendDisabled} onSelect={() => (later = true)}><Icon name="calendar-clock" />{WW.sendLater}…</ContextMenu.Item>
                {/if}
                {#if !side}
                  <ContextMenu.Separator class="sepr" />
                  <ContextMenu.Item class="pi" disabled={!text.trim() || uploading} onSelect={() => send('new')}><Icon name="square-pen" />{WT9.inNewThread}</ContextMenu.Item>
                {/if}
              </ContextMenu.Content>
            </ContextMenu.Portal>
          </ContextMenu.Root>
          {#if personalControls && id}<ContextGauge {id} />{/if}
        </span>
      {:else}
        <span class="sendr">
          <button class="send k" class:later={!!away} aria-label={sendLabel} aria-describedby={ctx ? ctxId : undefined} data-tip={touch ? undefined : [sendLabel, ctx, hints && whenWorking].filter(Boolean).join(' · ') + '|↵'} aria-disabled={sendDisabled || !!off || sending || !!pending} onclick={() => send()}><Icon name={away ? 'clock' : 'arrow-up'} /></button>
          {#if personalControls && id}<ContextGauge {id} />{/if}
        </span>
      {/if}
      {#if ctx}<span class="sr" id={ctxId}>{ctx}</span>{/if}
    </div>
  {#if canAttach}
    <input bind:this={fileIn} type="file" multiple hidden onchange={() => { files(fileIn?.files); if (fileIn) fileIn.value = ''; }} />
    {#if canCapture}
      <input bind:this={cameraIn} type="file" accept="image/*" capture="environment" hidden onchange={(e) => { files(e.currentTarget.files); e.currentTarget.value = ''; }} />
    {/if}
  {/if}
  </div>
</div>
{#if off && id}
  <div class="far-send" role="note">{off}</div>
{:else if hints && whenWorking}
  <span class="sr cwhen" id={popBase + '-timing'}>{whenWorking}</span>
{/if}
<!-- Round 28 (item 100 B): the one card at the thread's end (the agent's limit, the dev server, a long thread's fresh
     start), after the box in the page's order, so the beam still measures the box (its wrapper's first child), and
     drawn above it (endcard.css). -->
{#if !team}
  {#if id && !big && !side}<EndCard {id} />{/if}
{/if}
<!-- Round 26 (33): what waits in the outbox for this thread, in one line drawn above the box as the strip is
     (offline/WaitLine.svelte); tapped, its sheet lists each in the order it goes. -->
{#if waits.length && id}<WaitLine {id} list={waits} />{/if}
<!-- THREAD-24 (lane spend): about what sending costs, or why turns wait at a spent budget, over the box once there are
     words in it (spend.css). -->
{#if personalControls && id && !big && !side && app.has('spend') && text.trim()}{#await SendCostPart.get() then _}{#if SendCostPart.c}<SendCostPart.c {id} {text} />{/if}{/await}{/if}
{#if later}
  <LaterDialog {destination} onPick={sendAt} onDone={() => (later = false)} />
{/if}
{#if tools && tools.key === dkey}
  <ComposerSettings {text} repo={app.project(s?.projectId ?? nt?.projectId)?.repo} model={modelId ?? agent?.defaultModel}
    selected={tools.from < tools.to && tools.value === text} {wrap} done={() => tools = undefined} />
{/if}
{#if previewPrompt && previewPrompt.key === dkey}
  {@const preview = previewPrompt}
  <Ask title="Preview saved prompt" yes="Insert" disabled={preview.original !== text}
    onDone={() => previewPrompt = undefined}
    onYes={() => { previewPrompt = undefined; putPrompt(preview.value, preview.start, preview.end); }}>
    <pre class="prompt-preview">{preview.value}</pre>
  </Ask>
{/if}
{#if managing}
  <PromptsDialog onInsert={putPrompt} onDone={() => (managing = false)} />
{/if}


<style>
  .prompt-preview { max-height:45dvh; overflow:auto; white-space:pre-wrap; overflow-wrap:anywhere; user-select:text; }
  .fast-agent { position:relative; display:inline-flex; flex:none; }
  .fast-key { display:inline-flex; flex:none; gap:4px; align-items:center; padding:0 8px; height:28px; font-size:13px; border-radius:var(--radius-10); color:var(--color-m1); }
  .fast-key:hover { background:var(--color-hov); }
  .fast-key[aria-pressed=true] { background:var(--color-acc-pale); color:var(--color-acc-tx); font-weight:600; }
  @container cbox (max-width:480px) { .fast-key span {display:none} }
  .pending-send { display: flex; align-items: center; gap: 12px; flex: 1 0 100%; width: 100%; padding: 4px 0; font-size: 13px; }
  .pending-send { justify-content: space-between; color: var(--color-m1); }
  .prediction { position: absolute; inset: 0; overflow: hidden; pointer-events: none; user-select: none;
    visibility: hidden; white-space: pre-wrap; overflow-wrap: break-word; color: var(--color-m2); z-index: 1; }
  .prediction.visible { visibility: visible; }
  .typed { visibility: hidden; }
  textarea.predicting::placeholder { opacity: 0; }
</style>

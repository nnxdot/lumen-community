<script lang="ts">
  // r23-dictionary: Settings → Voice → Dictionary. Her own words for dictation, each with how it may sound, kept on
  // the computer (its settings) and so on every device connected to it; and how many words dictation knows by itself
  // (dictionary/words.ts). Add a word, change one (it comes back into the fields), remove one.
  import { useApp } from '../state/context';
  import { setSettings } from '../state/settings';
  import Icon from '../ui/Icon.svelte';
  import { WD } from './words-dictionary';
  import { DICT_MAX, DICT_SOUNDS_MAX, DICT_TEXT_MAX, dropWord, putWord, type Refused } from './dictionary/own';
  import { knownCount } from './dictionary/dictation';

  const app = useApp();
  const touch = $derived(app.layout !== 'computer');
  const list = $derived(app.settings?.dictionary ?? []);
  const known = $derived(knownCount(app));
  const host = $derived(app.machines.find((m) => m.self)?.name ?? app.machineName);
  let word = $state('');
  let sounds = $state('');
  let editing = $state<number | null>(null);
  let busy = $state(false);
  let wordEl = $state<HTMLInputElement>();

  const why: Record<Refused, string> = {
    empty: '',
    full: WD.full(DICT_MAX),
    long: WD.tooLong(DICT_TEXT_MAX),
    many: WD.tooMany(DICT_SOUNDS_MAX),
    there: '',
  };

  async function save(e?: Event) {
    e?.preventDefault();
    if (busy) return;
    const r = putWord(list, word, sounds, editing ?? undefined);
    if ('refused' in r) {
      if (r.refused === 'there') app.warn(WD.there(list.find((o) => o.word.toLowerCase() === word.trim().toLowerCase())?.word ?? word.trim()));
      else if (why[r.refused]) app.warn(why[r.refused]);
      return;
    }
    busy = true;
    const w = word.trim();
    const ok = await setSettings(app, { dictionary: r.list }, editing === null ? WD.added(w) : WD.saved(w));
    busy = false;
    if (!ok) return;
    word = '';
    sounds = '';
    editing = null;
    wordEl?.focus();
  }
  function change(i: number) {
    editing = i;
    word = list[i].word;
    sounds = (list[i].sounds ?? []).join(', ');
    wordEl?.focus();
  }
  function cancel() {
    editing = null;
    word = '';
    sounds = '';
  }
  async function remove(i: number) {
    const w = list[i].word;
    if (editing === i) cancel();
    else if (editing !== null && editing > i) editing--;
    await setSettings(app, { dictionary: dropWord(list, i) }, WD.removed(w));
  }
</script>

<h4 class="hd vdhd">{WD.head}</h4>
<div class="card vdict" class:touch>
  <div class="vdtop">
    <b>{WD.yours}</b>
    <span>{WD.help}</span>
  </div>
  <form class="vdform" onsubmit={save}>
    <label class="vdf">
      <span class="vdl">{WD.word}</span>
      <input class="field" bind:this={wordEl} bind:value={word} placeholder={WD.wordPh} maxlength={DICT_TEXT_MAX} autocomplete="off" autocapitalize="off" spellcheck="false" />
    </label>
    <label class="vdf vdsounds">
      <span class="vdl">{WD.sounds}</span>
      <input class="field" bind:value={sounds} placeholder={WD.soundsPh} autocomplete="off" autocapitalize="off" spellcheck="false" />
      {#if touch}<small class="vdhelp">{WD.soundsHelp}</small>{/if}
    </label>
    <span class="vdkeys">
      {#if editing !== null}<button type="button" class="btn out k" onclick={cancel}>{WD.cancel}</button>{/if}
      <button type="submit" class="btn out k vdadd" disabled={busy || !word.trim()}>{#if editing === null}<Icon name="plus" size={14} />{WD.add}{:else}{WD.save}{/if}</button>
    </span>
  </form>
  {#if !touch}<p class="vdhelp">{WD.soundsHelp}</p>{/if}
  {#if list.length}
    <ul class="vdlist" aria-label={WD.yours}>
      {#each list as d, i (d.word)}
        <li class="vdrow" class:on={editing === i}>
          <span class="vdw">
            <b>{d.word}</b>
            {#if d.sounds?.length}<span>{WD.soundsLike(d.sounds)}</span>{/if}
          </span>
          <button class="ib k" aria-label={WD.change(d.word)} data-tip={WD.change(d.word)} onclick={() => change(i)}><Icon name="pencil" size={touch ? 18 : 14} /></button>
          <button class="ib k" aria-label={WD.remove(d.word)} data-tip={WD.remove(d.word)} onclick={() => void remove(i)}><Icon name="x" size={touch ? 18 : 14} /></button>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="vdnone">{WD.none}</p>
  {/if}
  <p class="vdfoot">{WD.known(known)} {WD.keptOn(host)}</p>
</div>

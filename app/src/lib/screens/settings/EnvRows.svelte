<script lang="ts">
  // r13-agents (Sam's item 16): an agent's own environment values as rows of name = value, each a secret or not (a
  // name that looks like a key's is marked secret by itself until she changes it), a kept secret shown as "Kept
  // safely" and replaced only by typing a new one, a value that is a secret masked as it is typed. Used by Add an
  // agent and by an agent's own row (AgentEnvPart.svelte). The rows are the caller's (`bind:rows`).
  import Icon from '../../ui/Icon.svelte';
  import { WAE } from './words-agent-env';
  import { blankRow, goodKey, looksSecret, valueLooksSecret, KEY_HINT, type EnvRow } from './agent-env';
  import './agent-env.css';

  let { rows = $bindable([]), agentId, store = 'keystore', tried = false }: { rows?: EnvRow[]; agentId: string; store?: 'keystore' | 'file'; tried?: boolean } = $props();
  const hint = $derived(KEY_HINT[agentId.split('~')[0]] ?? []);
  function add() {
    rows = [...rows, blankRow()];
  }
  function drop(i: number) {
    rows = rows.filter((_, k) => k !== i);
  }
  // A name or a value that looks like a secret's makes it one, until she sets the box herself.
  function typed(r: EnvRow) {
    if (!r.touched && !r.kept) r.secret = looksSecret(r.key) || valueLooksSecret(r.value);
  }
  const twice = (i: number) => rows.some((x, k) => k !== i && x.key.trim() && x.key.trim().toUpperCase() === rows[i].key.trim().toUpperCase());
</script>

<div class="aenv" data-agent-env={agentId}>
  {#if rows.length}
    <div class="aevals">
      {#each rows as r, i (i)}
        {@const bad = tried && !!r.key.trim() && (!goodKey(r.key.trim()) || twice(i))}
        <div class="aeval">
          <input class="field mono" bind:value={r.key} oninput={() => typed(r)} aria-label="{WAE.key} {i + 1}" aria-invalid={bad} placeholder={hint[0] ?? WAE.keyPh} autocomplete="off" autocapitalize="off" spellcheck="false" />
          <span class="aeeq" aria-hidden="true">=</span>
          {#if r.secret}
            <input class="field mono" type="password" bind:value={r.value} aria-label="{WAE.value} {i + 1}" placeholder={r.kept ? WAE.secretKept : ''} data-tip={r.kept ? WAE.secretKeptTip : undefined} autocomplete="new-password" spellcheck="false" />
          {:else}
            <input class="field mono" bind:value={r.value} oninput={() => typed(r)} aria-label="{WAE.value} {i + 1}" autocomplete="off" autocapitalize="off" spellcheck="false" />
          {/if}
          <!-- Round 18 (lane shell, a tester's note): Secret is an eye key, not a box: the eye while the value is shown,
               struck through while it is a secret (masked, kept safely); pressed is secret, for a screen reader. -->
          <button type="button" class="ib k aeye" aria-label={WAE.secret} aria-pressed={r.secret} data-tip={r.secret ? WAE.secretOn : WAE.secretOff} onclick={() => ((r.secret = !r.secret), (r.touched = true))}><Icon name={r.secret ? 'eye-off' : 'eye'} size={15} /></button>
          <button type="button" class="ib k" aria-label={WAE.remove(r.key)} data-tip={WAE.remove(r.key)} onclick={() => drop(i)}><Icon name="x" size={14} /></button>
        </div>
      {/each}
    </div>
  {/if}
  <button type="button" class="btn out sm k aeadd" onclick={add}><Icon name="plus" size={14} />{WAE.add}</button>
  {#if hint.length}<p class="aehint">{WAE.keyHint(hint)}</p>{/if}
  <p class="aehint" data-key-terms>{agentId.split('~')[0] === 'antigravity' ? WAE.keyTermsAgy : WAE.keyTerms}</p>
  {#if rows.some((r) => r.secret)}<p class="aehint">{store === 'file' ? WAE.file : WAE.keystore}</p>{/if}
</div>

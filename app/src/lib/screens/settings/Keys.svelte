<script lang="ts">
  // Keys (polish10-computer p14; UI-RULES.md section 14; round 23 settings, index.html "keys" and polish 20): every key
  // on a computer, grouped by where it works (a list, a request or a question, the message box, anywhere), with a
  // search over them by action or by key. Each key is a raised cap with this computer's own symbols (⌘ on a Mac, Ctrl
  // on a PC), drawn through the theme (Phosphor's caps are square), and each row's action in plain words. To read:
  // nothing here changes a key. Two columns where the pop-up has room, one where it has not.
  import './r9.css';
  import './keys-r23s.css';
  import { useApp } from '../../state/context';
  import Icon from '../../ui/Icon.svelte';
  import { WS } from '../../words-settings';
  import { W9 } from './words-r9';
  import { WRS } from './words-r23s-rest';
  import { findKeys, keyGroups } from './keys-r23s';

  const app = useApp();
  let q = $state('');
  const groups = $derived(keyGroups(app.os));
  const shown = $derived(findKeys(groups, q));
</script>

<h4 class="hd sr">{WS.keysHead}</h4>
<p class="snote out">{WS.keysText}</p>
<label class="licf kfind">
  <Icon name="search" size={14} />
  <input type="search" bind:value={q} aria-label={WRS.findLabel} placeholder={WRS.find} spellcheck="false" autocomplete="off" onkeydown={(e) => e.key === 'Escape' && q && (e.stopPropagation(), (q = ''))} />
</label>
{#if !shown.length}
  <p class="emptybox kempty" role="status">{WRS.noneFound(q.trim())}</p>
{:else}
  <div class="kgroups">
    {#each shown as g (g.id)}
      <section class="kgroup" aria-labelledby="kg-{g.id}">
        <h5 class="kgh" id="kg-{g.id}"><Icon name={g.icon} size={15} />{W9.keysGroups[g.id]}</h5>
        <div class="card">
          <dl class="kv keysl">
            {#each g.rows as r, i (i)}
              <dt>
                {#each r.alts as ks, j (j)}{#if j}<span class="kor">{W9.or}</span>{/if}<span class="kcaps">{#each ks as k, n (n)}<kbd class="kcap" class:wide={k.length > 1}>{k}</kbd>{/each}</span>{/each}
              </dt>
              <dd>{r.what}</dd>
            {/each}
          </dl>
        </div>
      </section>
    {/each}
  </div>
{/if}

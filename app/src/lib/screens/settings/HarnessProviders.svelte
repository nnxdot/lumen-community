<script lang="ts">
  import { tick } from 'svelte';
  import { blankRow, type EnvRow } from './agent-env';
  import { WAE } from './words-agent-env';
  import Icon from '../../ui/Icon.svelte';

  let { rows = $bindable([]), store }: { rows: EnvRow[]; store: 'file' | 'keystore' } = $props();
  // Keep the order in sync with the engine's model defaults.
  const providers = [
    ['OpenCode Go', 'OPENCODE_GO_API_KEY', 'GO_MODELS', 'Included models', 'Subscription', 'opencode'],
    ['OpenCode', 'OPENCODE_API_KEY', 'OPENCODE_MODELS', 'DeepSeek and GLM Flash', 'Pay as you go', 'opencode'],
    ['OpenAI', 'OPENAI_API_KEY', 'OPENAI_MODELS', 'gpt-5-mini', 'API key', 'globe'],
    ['Anthropic', 'ANTHROPIC_API_KEY', 'ANTHROPIC_MODELS', 'claude-sonnet-4-6', 'API key', 'globe'],
    ['Google Gemini', 'GEMINI_API_KEY', 'GEMINI_MODELS', 'gemini-2.5-flash', 'API key', 'gemini'],
    ['OpenRouter', 'OPENROUTER_API_KEY', 'OPENROUTER_MODELS', '', 'API key', 'layers'],
    ['Ollama', '', 'OLLAMA_MODELS', '', 'Local · Port 11434', 'monitor'],
    ['LM Studio', '', 'LMSTUDIO_MODELS', '', 'Local · Port 1234', 'server'],
  ];
  const available = $derived(providers.filter(([,key,models]) => !rows.some(r => r.key===key || r.key===models)));
  const ids = ['go','zen','openai','anthropic','gemini','router','ollama','studio'];
  const defaults = [
    'deepseek-v4.1-flash,glm-5.3-flash,deepseek-v4-pro,glm-5.4,glm-5.3,deepseek-v4.1-flash-fast,glm-5.3-fast,mimo-v2.6-flash,hy4-flash,kimi-k3.1-pro',
    'deepseek-v4.1-flash,glm-5.3-flash','gpt-5-mini','claude-sonnet-4-6','gemini-2.5-flash'
  ];
  const choices = $derived(providers.flatMap(([label,,key],i) => {
    const list = rows.find(r => r.key===key);
    if (!list) return [];
    const models = (list.value.trim() || defaults[i] || '').split(',').map(m=>m.trim()).filter(Boolean);
    return [...new Set(models)].map(m=>({id:ids[i]+'/'+m,label:label+' · '+m}));
  }));
  const recovery = $derived(rows.find(r=>r.key==='PRISM_RECOVERY')?.value ?? '');
  const fallbackModel = $derived(rows.find(r=>r.key==='PRISM_FALLBACK')?.value ?? '');
  function option(key:string, value:string) {
    rows = rows.filter(r=>r.key!==key);
    if (value) rows.push({...blankRow(),key,value});
  }
  $effect(()=>{
    if (fallbackModel && !choices.some(c=>c.id===fallbackModel)) option('PRISM_FALLBACK','');
  });
  let root: HTMLDivElement;
  let picker = $state<HTMLSelectElement>();

  async function add(name: string) {
    const p = available.find(([label]) => label===name);
    if (!p) return;
    if (p[1]) rows.push({...blankRow(), key:p[1], secret:true});
    rows.push({...blankRow(), key:p[2]});
    await tick();
    root?.querySelector<HTMLInputElement>('[data-source="'+p[2]+'"] input')?.focus();
  }
  async function remove(key: string, models: string) {
    rows = rows.filter(r => r.key!==key && r.key!==models);
    await tick();
    (picker ?? root?.querySelector<HTMLButtonElement>('.choice'))?.focus();
  }
  // A key set through an older environment editor might have no model override.
  for (const [,key,models] of providers) {
    if (key && rows.some(r=>r.key===key) && !rows.some(r=>r.key===models)) rows.push({...blankRow(),key:models});
  }
</script>

{#snippet mark(icon: string)}
  <span class="provider-icon">
    {#if icon==='opencode' || icon==='gemini'}
      <img src={'/agents/'+icon+'.svg'} width="18" height="18" alt="" />
    {:else}
      <Icon name={icon} size={19}/>
    {/if}
  </span>
{/snippet}

<div class="sources" bind:this={root}>
  <div class="bar">
    <strong>Providers</strong>
    {#if available.length && available.length < providers.length}
      <div class="add">
        <Icon name="plus" size={15}/> Add provider
        <select bind:this={picker} aria-label="Add provider" onchange={e=>{void add(e.currentTarget.value);e.currentTarget.value=''}}>
          <option value="" disabled selected>Add provider</option>
          {#each available as [name,,,,type]}
            <option value={name}>{name}{name==='OpenCode' ? ' · '+type : ''}</option>
          {/each}
        </select>
      </div>
    {/if}
  </div>
  {#if available.length===providers.length}
    <div class="choices">
      {#each providers as [name,,,,type,icon]}
        <button class="choice k" type="button" onclick={()=>add(name)} aria-label={'Add '+name}>
          {@render mark(icon)}
          <span class="identity"><b>{name}</b><small>{type}</small></span>
          <Icon name="plus" size={16}/>
        </button>
      {/each}
    </div>
  {:else}
    <div class="providers">
      {#each providers as [name, key, models, fallback, type, icon] (models)}
        {@const credential=key ? rows.find(r=>r.key===key) : undefined}
        {@const list=rows.find(r=>r.key===models)}
        {#if list}
          <section data-source={models} aria-label={name}>
            <header>
              {@render mark(icon)}
              <div class="identity"><b>{name}</b><small>{type}</small></div>
              <button type="button" class="ib k" aria-label={WAE.remove(name)} data-tip={WAE.remove(name)} onclick={()=>remove(key,models)}><Icon name="x" size={15}/></button>
            </header>
            <div class="fields">
              {#if credential}
                <label>API key<input class="field" type="password" autocomplete="off" required={!credential.kept} placeholder={credential.kept ? WAE.secretKept : 'Paste API key'} bind:value={credential.value} /></label>
              {/if}
              <label><span>Model IDs{#if fallback}<span class="muted"> (optional)</span>{/if}</span>
                <input class="field" spellcheck="false" autocapitalize="off" autocomplete="off" required={!fallback} bind:value={list.value} placeholder={fallback || (key ? 'provider/model' : 'Enter installed model IDs')} />
              </label>
            </div>
          </section>
        {/if}
      {/each}
    </div>
    <small>Separate model IDs with commas. {#if rows.some(r=>r.secret)}Leave optional IDs blank for the defaults.{/if}</small>
    <section class="continuity">
      <label>Fallback model
        <select class="field" value={fallbackModel} onchange={e=>option('PRISM_FALLBACK',e.currentTarget.value)}>
          <option value="">Off</option>
          {#each choices as item}<option value={item.id}>{item.label}</option>{/each}
        </select>
      </label>
      <small>Switch once on outages or usage limits within the same provider. Model prices may differ.</small>
      <label class="resume"><input type="checkbox" checked={!!recovery} onchange={e=>option('PRISM_RECOVERY',e.currentTarget.checked?'safe':'')}/> Resume after a restart</label>
      <small>Continue an interrupted investigation once in a personal thread.</small>
      {#if recovery}
        <div class="saved">
          <label class="resume"><input type="checkbox" checked={recovery==='edits'} onchange={e=>option('PRISM_RECOVERY',e.currentTarget.checked?'edits':'safe')}/> Include saved edits</label>
          <small>Resume at a completed checkpoint if saved files still match. An interrupted command needs your review.</small>
        </div>
      {/if}
      <label class="resume"><input type="checkbox" checked={rows.some(r=>r.key==='PRISM_REVIEW')} onchange={e=>option('PRISM_REVIEW',e.currentTarget.checked?'parallel':'')}/> Parallel review</label>
      <small>Allow up to three read-only helpers on your model. Prism can review multi-file changes automatically in Auto or Full access. Uses additional tokens.</small>
    </section>
  {/if}

  {#if rows.some(r=>r.secret) || available.length===providers.length}
    <div class="privacy">
      <Icon name="lock" size={16}/>
      <small>{#if rows.some(r=>r.secret)}{store==='file'?WAE.file:WAE.keystore} {/if}Cloud providers receive your prompts, attachments and tool results. API charges may apply.</small>
    </div>
  {/if}
</div>

<style>
  .sources{display:grid;grid-template-columns:minmax(0,1fr);gap:9px;min-width:0;container-type:inline-size;color:var(--color-tx);font-size:13px}
  .bar,header,.add,.choice,.provider-icon,.privacy{display:flex;align-items:center}
  .bar,header,.choice{gap:10px}
  .bar{justify-content:space-between;min-height:30px}
  .continuity{background:var(--color-raise);border:1px solid var(--color-line);border-radius:var(--radius-14);gap:6px}
  .continuity label{display:grid;gap:6px;min-width:0;font-weight:500}
  .continuity select{width:100%;min-width:0;text-overflow:ellipsis}
  .continuity .resume{display:flex;align-items:center;gap:8px;margin-top:6px}
  .saved{display:grid;gap:5px;margin-inline-start:22px}
  .resume input{flex:none}
  .resume input{accent-color:var(--color-acc)}
  .bar strong{font-size:14px;font-weight:600;letter-spacing:-.01em}
  .add{position:relative;color:var(--color-acc-tx);font-weight:550;gap:4px;border-radius:var(--radius-9);min-height:30px;padding:0 7px}
  .add:hover,.choice:hover{background:color-mix(in srgb,var(--color-acc) 7%,transparent)}
  .add select{cursor:pointer;position:absolute;inset:0;width:100%;height:100%;opacity:0;margin:0}
  .add:focus-within{outline:2px solid var(--color-acc);outline-offset:2px}
  .choices,.providers{background:var(--color-raise);border:1px solid var(--color-line);border-radius:var(--radius-14);overflow:hidden}
  .choices{display:grid;grid-template-columns:repeat(2,minmax(0,1fr))}
  .choice{min-width:0;padding:12px 14px;text-align:start;color:var(--color-m1);background:none;border:0;font:inherit;cursor:pointer}
  .choice:focus-visible{outline:2px solid var(--color-acc);outline-offset:-3px}
  .choice:nth-child(odd){border-inline-end:1px solid var(--color-line)}
  .choice:nth-child(n+3),section+section{border-top:1px solid var(--color-line)}
  .provider-icon{justify-content:center;border-radius:var(--radius-10);flex:none;width:32px;height:32px;color:var(--color-acc-tx);background:color-mix(in srgb,var(--color-acc) 9%,transparent)}
  .provider-icon:has(img){background:var(--color-on-fill)}
  .identity{flex:1;display:grid;gap:1px;line-height:1.3;overflow-wrap:anywhere}
  b{color:var(--color-tx);font-weight:560}
  small,.muted{color:var(--color-m1);font-size:12px;line-height:1.45;font-weight:400}
  section{padding:13px 15px 15px;display:grid;gap:10px}
  header .ib{color:var(--color-m1);margin-inline-end:-5px}
  .fields{display:flex;gap:12px}
  .fields label{display:grid;flex:1;gap:5px;min-width:0;font-size:12.5px;font-weight:500}
  .fields .field{width:100%;min-width:0;margin:0;font-weight:400;font-size:13px;min-height:35px}
  .muted{margin-inline-start:3px}
  .privacy{gap:8px;align-items:flex-start;margin-top:6px;color:var(--color-m1)}
  .privacy :global(.ic){flex:none;margin-top:1px}
  @container (max-width:440px) {
    .choices{grid-template-columns:1fr}
    .choice:nth-child(odd){border-inline-end:0}
    .choices .choice+.choice{border-top:1px solid var(--color-line)}
    .fields{flex-direction:column;gap:9px}
    section{padding:10px 12px 12px}
  }
  @media(pointer:coarse){.fields .field,.ib,.add{min-height:44px;font-size:16px}.ib{min-width:44px}.add{font-size:14px}}
</style>

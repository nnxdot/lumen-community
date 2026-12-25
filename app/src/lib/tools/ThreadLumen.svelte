<script lang="ts">
  // "Let it use Lumen" for one thread (docs/TOOLS.md): in a computer's More menu (a tick), and in a phone's sheet (a
  // row). Changed, the toast says in one line what its agent may do now.
  import './icons-tools';
  import './tools.css';
  import { DropdownMenu } from 'bits-ui';
  import { useApp } from '../state/context';
  import Icon from '../ui/Icon.svelte';
  import { WTL } from './words-tools';

  let { id, part, onPick }: { id: string; part: 'menu' | 'row'; onPick?: () => void } = $props();
  const app = useApp();
  const s = $derived(app.shells.get(id));
  const on = $derived(s ? (s.lumenTools ?? app.settings?.threadsUseLumen ?? true) !== false : true);
  async function flip() {
    onPick?.();
    const next = !on;
    try {
      await app.engine.call('thread.update', { id, lumenTools: next });
      app.say(next ? WTL.threadOn : WTL.threadOff);
    } catch (e) {
      app.fail(e);
    }
  }
</script>

{#if app.has('thread-tools') && s}
  {#if part === 'menu'}
    <DropdownMenu.CheckboxItem class="pi tlmi" checked={on} onCheckedChange={() => void flip()} data-tip={on ? WTL.allows : WTL.offAllows}>
      <Icon name="tl-wrench" />{WTL.threadMenu}<span class="tlck">{#if on}<Icon name="check" size={14} />{/if}</span>
    </DropdownMenu.CheckboxItem>
  {:else}
    <button class="mrow k tlrow" role="switch" aria-checked={on} onclick={() => void flip()}>
      <Icon name="tl-wrench" size={15} /><span class="tlrt"><span>{WTL.threadMenu}</span><small>{on ? WTL.rowOn : WTL.rowOff}</small></span><span class="bx" class:on>{#if on}<Icon name="check" size={10} />{/if}</span>
    </button>
  {/if}
{/if}

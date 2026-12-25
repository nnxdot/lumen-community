<script lang="ts">
  // On Linux only: what this desktop's notifications lack (src-tauri/src/linux.rs asks the session's bus), under the
  // notifications' own lines. A desktop with no tray is said in the choices themselves (Notifications.svelte).
  import Icon from '../../ui/Icon.svelte';
  import type { LinuxDesktop } from '../../shell/types';
  import { noticesLine } from './words-linux';

  let { desktop }: { desktop?: LinuxDesktop } = $props();
  const line = $derived(noticesLine(desktop));
</script>

{#if line}<p class="snote out ntnote" role="status"><Icon name="circle-alert" size={14} />{line}</p>{/if}

<script lang="ts">
  import Icon from '../../ui/Icon.svelte';
</script>
<span aria-hidden="true"><Icon name="zap" size={10} /></span>
<style>
  span { position:absolute; top:-7px; inset-inline-end:-7px; display:grid; place-items:center; width:14px; height:14px; border-radius:var(--radius-pill); background:var(--color-acc); color:var(--color-acc-on); box-shadow:0 0 0 1.5px var(--color-pop); pointer-events:none; }
</style>

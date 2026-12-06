<script lang="ts">
  let { icon, name, size = 13 }: { icon: string; name: string; size?: number } = $props();
</script>

{#if icon}
  <span class="service-icon" role="img" aria-label={name} title={name} style:--icon-size={`${size}px`}>
    <span aria-hidden="true">{@html icon}</span>
  </span>
{:else}
  <span>{name}</span>
{/if}

<style>
  .service-icon,
  .service-icon > span {
    display: inline-flex;
    flex: none;
    color: rgb(var(--m1));
  }
  .service-icon :global(svg) {
    width: var(--icon-size);
    height: var(--icon-size);
  }
</style>

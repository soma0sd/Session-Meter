<script lang="ts">
  import { bandColor, shownPct, type WidgetStyleProps } from "./types";

  // Ten-cell gauge coloured by how much is left (danger below 20%, warning below 50%), with the
  // primary % and the secondary % beside it. Compact only.
  let {
    displayMode,
    primaryPct,
    secondaryPct,
    hasSecondary = true,
  }: WidgetStyleProps = $props();

  const pShown = $derived(shownPct(primaryPct, displayMode));
  const sShown = $derived(shownPct(secondaryPct, displayMode));
  // Cells follow the shown value (so "used" fills up, "remaining" drains); the colour always
  // follows what is left.
  const cells = $derived(Math.ceil(pShown / 10));
  const color = $derived(bandColor(100 - Math.max(0, Math.min(100, primaryPct))));
</script>

<div class="sb">
  <div class="cells">
    {#each Array(10) as _, i}
      <i style={i < cells ? `background:${color}` : ""}></i>
    {/each}
  </div>
  <span class="p">{pShown}%</span>
  {#if hasSecondary}
    <span class="s">{sShown}%</span>
  {/if}
</div>

<style>
  .sb {
    display: flex;
    align-items: center;
    gap: 7px;
    white-space: nowrap;
  }
  .cells {
    display: flex;
    gap: 2px;
  }
  i {
    display: block;
    width: 6px;
    height: 14px;
    border-radius: 2px;
    background: rgb(var(--track));
  }
  .p {
    font-size: 0.86rem;
    font-weight: 800;
    color: rgb(var(--fg));
    font-variant-numeric: tabular-nums;
  }
  .s {
    font-size: 0.72rem;
    font-weight: 700;
    color: rgb(var(--m2));
    font-variant-numeric: tabular-nums;
  }
</style>

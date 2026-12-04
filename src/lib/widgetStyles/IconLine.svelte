<script lang="ts">
  import { bandColor, shownPct, type WidgetStyleProps } from "./types";

  // Single-line gauge for the icon-only layout: ten cells, the primary %, and the secondary %
  // only when it differs from the primary (a duplicate such as 100% / 100% adds width, not
  // information). The service icon is drawn by `ServiceCell`, not here. Compact only.
  let {
    displayMode,
    primaryPct,
    secondaryPct,
    hasSecondary = true,
  }: WidgetStyleProps = $props();

  const pShown = $derived(shownPct(primaryPct, displayMode));
  const sShown = $derived(shownPct(secondaryPct, displayMode));
  const showSecondary = $derived(hasSecondary && sShown !== pShown);
  const cells = $derived(Math.ceil(pShown / 10));
  const color = $derived(bandColor(100 - Math.max(0, Math.min(100, primaryPct))));
</script>

<div class="il">
  <div class="cells">
    {#each Array(10) as _, i}
      <i style={i < cells ? `background:${color}` : ""}></i>
    {/each}
  </div>
  <!-- Fixed three-digit width so a value crossing 100% does not resize the window. -->
  <span class="p">{pShown}%</span>
  {#if showSecondary}
    <span class="s">{sShown}%</span>
  {/if}
</div>

<style>
  .il {
    display: flex;
    align-items: center;
    gap: 6px;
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
    min-width: 3.4ch;
    text-align: right;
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

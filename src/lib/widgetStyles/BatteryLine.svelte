<script lang="ts">
  import { formatClock } from "../countdown";
  import { bandColor, shownPct, type WidgetStyleProps } from "./types";

  // Single-line battery gauge: ten cells for the primary window, the primary % and its reset
  // clock, then the secondary % and its reset clock. The service icon is drawn by `ServiceCell`,
  // not here (this style hides the title row). Compact only.
  let {
    displayMode,
    primaryPct,
    secondaryPct,
    hasSecondary = true,
    primaryResetMs,
    secondaryResetMs,
  }: WidgetStyleProps = $props();

  const pShown = $derived(shownPct(primaryPct, displayMode));
  const sShown = $derived(shownPct(secondaryPct, displayMode));
  const cells = $derived(Math.ceil(pShown / 10));
  const color = $derived(bandColor(100 - Math.max(0, Math.min(100, primaryPct))));
</script>

<div class="bl">
  <div class="cells">
    {#each Array(10) as _, i}
      <i style={i < cells ? `background:${color}` : ""}></i>
    {/each}
  </div>
  <!-- Fixed width so a value crossing 100% does not resize the window. -->
  <span class="p">{pShown}%</span>
  <span class="r">{formatClock(primaryResetMs)}</span>
  {#if hasSecondary}
    <span class="s">{sShown}%</span>
    <span class="r">{formatClock(secondaryResetMs)}</span>
  {/if}
</div>

<style>
  .bl {
    display: flex;
    align-items: center;
    gap: 5px;
    white-space: nowrap;
  }
  .cells {
    display: flex;
    gap: 1px;
    margin-right: 1px;
  }
  i {
    display: block;
    width: 4px;
    height: 11px;
    border-radius: 1.5px;
    background: rgb(var(--track));
  }
  .p {
    min-width: 3.1ch;
    text-align: right;
    font-size: calc(0.8rem * var(--widget-font-scale, 1));
    font-weight: 800;
    color: rgb(var(--fg));
    font-variant-numeric: tabular-nums;
  }
  .s {
    min-width: 3.1ch;
    text-align: right;
    font-size: calc(0.7rem * var(--widget-font-scale, 1));
    font-weight: 700;
    color: rgb(var(--m2));
    font-variant-numeric: tabular-nums;
  }
  .r {
    font-size: calc(0.58rem * var(--widget-font-scale, 1));
    color: rgb(var(--fg-muted));
    font-variant-numeric: tabular-nums;
  }
</style>

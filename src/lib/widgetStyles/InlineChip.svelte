<script lang="ts">
  import { formatClock } from "../countdown";
  import { shownPct, type WidgetStyleProps } from "./types";

  // One-line readout: primary %, a short bar, secondary %, reset clock. Compact only.
  let {
    displayMode,
    primaryPct,
    secondaryPct,
    hasSecondary = true,
    primaryResetMs,
    secondaryResetMs,
    primaryLabel,
    secondaryLabel,
  }: WidgetStyleProps = $props();

  const pShown = $derived(shownPct(primaryPct, displayMode));
  const sShown = $derived(shownPct(secondaryPct, displayMode));
</script>

<div class="chip">
  <span class="p" title={primaryLabel}>{pShown}%</span>
  <div class="bar"><div class="fill" style="width:{pShown}%"></div></div>
  <span class="reset">{formatClock(primaryResetMs)}</span>
  {#if hasSecondary}
    <span class="s" title={secondaryLabel}>{sShown}%</span>
    <span class="reset">{formatClock(secondaryResetMs)}</span>
  {/if}
</div>

<style>
  .chip {
    display: flex;
    align-items: center;
    gap: 5px;
    white-space: nowrap;
  }
  .p {
    font-size: calc(0.8rem * var(--widget-font-scale, 1));
    font-weight: 800;
    color: rgb(var(--m1));
    font-variant-numeric: tabular-nums;
  }
  .s {
    font-size: calc(0.76rem * var(--widget-font-scale, 1));
    font-weight: 700;
    color: rgb(var(--m2));
    font-variant-numeric: tabular-nums;
  }
  .bar {
    width: 32px;
    height: 5px;
    border-radius: 3px;
    background: rgb(var(--track));
    overflow: hidden;
  }
  .fill {
    height: 100%;
    border-radius: 3px;
    background: rgb(var(--m1));
    transition: width 0.4s cubic-bezier(0.1, 0.8, 0.3, 1);
  }
  .reset {
    font-size: calc(0.58rem * var(--widget-font-scale, 1));
    color: rgb(var(--fg-muted));
    font-variant-numeric: tabular-nums;
  }
</style>

<script lang="ts">
  import { formatClock } from "../countdown";
  import { shownPct, type WidgetStyleProps } from "./types";

  // Text first: the primary %, the secondary %, the reset clock, and a 2px progress underline.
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
</script>

<div class="no">
  <div class="row">
    <span class="p">{pShown}%</span>
    <span class="reset">{formatClock(primaryResetMs)}</span>
    {#if hasSecondary}
      <span class="s">{sShown}%</span>
      <span class="reset">{formatClock(secondaryResetMs)}</span>
    {/if}
  </div>
  <div class="line"><div class="fill" style="width:{pShown}%"></div></div>
</div>

<style>
  .no {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 72px;
  }
  .row {
    display: flex;
    align-items: baseline;
    gap: 5px;
    white-space: nowrap;
  }
  .p {
    font-size: calc(0.9rem * var(--widget-font-scale, 1));
    font-weight: 800;
    color: rgb(var(--m1));
    font-variant-numeric: tabular-nums;
  }
  .s {
    font-size: calc(0.7rem * var(--widget-font-scale, 1));
    font-weight: 700;
    color: rgb(var(--m2));
    font-variant-numeric: tabular-nums;
  }
  .reset {
    font-size: calc(0.58rem * var(--widget-font-scale, 1));
    color: rgb(var(--fg-muted));
    font-variant-numeric: tabular-nums;
  }
  .line {
    height: 2px;
    background: rgb(var(--track));
  }
  .fill {
    height: 100%;
    background: rgb(var(--m1));
    transition: width 0.4s cubic-bezier(0.1, 0.8, 0.3, 1);
  }
</style>

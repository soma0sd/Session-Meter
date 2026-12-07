<script lang="ts">
  import { formatClock } from "../countdown";
  import { shownPct, type WidgetStyleProps } from "./types";

  // Two thin bars, one per window, each with its window name before and its value after.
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

<div class="tb">
  <span class="k">{primaryLabel}</span>
  <div class="bar"><div class="fill p" style="width:{pShown}%"></div></div>
  <span class="v p">{pShown}%</span>
  <span class="r">{formatClock(primaryResetMs)}</span>
  {#if hasSecondary}
    <span class="k">{secondaryLabel}</span>
    <div class="bar"><div class="fill s" style="width:{sShown}%"></div></div>
    <span class="v s">{sShown}%</span>
    <span class="r">{formatClock(secondaryResetMs)}</span>
  {/if}
</div>

<style>
  .tb {
    display: grid;
    grid-template-columns: auto 56px auto auto;
    gap: 2px 5px;
    align-items: center;
    white-space: nowrap;
  }
  .r {
    font-size: calc(0.58rem * var(--widget-font-scale, 1));
    color: rgb(var(--fg-muted));
    font-variant-numeric: tabular-nums;
  }
  .k {
    font-size: calc(0.64rem * var(--widget-font-scale, 1));
    color: rgb(var(--fg-muted));
    white-space: var(--widget-label-wrap, nowrap);
  }
  .v {
    font-size: calc(0.68rem * var(--widget-font-scale, 1));
    font-weight: 700;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .v.p {
    color: rgb(var(--m1));
  }
  .v.s {
    color: rgb(var(--m2));
  }
  .bar {
    height: 4px;
    border-radius: 2px;
    background: rgb(var(--track));
    overflow: hidden;
  }
  .fill {
    height: 100%;
    border-radius: 2px;
    transition: width 0.4s cubic-bezier(0.1, 0.8, 0.3, 1);
  }
  .fill.p {
    background: rgb(var(--m1));
  }
  .fill.s {
    background: rgb(var(--m2));
  }
</style>

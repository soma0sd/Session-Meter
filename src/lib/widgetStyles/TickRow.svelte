<script lang="ts">
  import { formatClock } from "../countdown";
  import { shownPct, type WidgetStyleProps } from "./types";

  // One-line gauge in two thin tick rows: the primary window's % and reset clock on the left, two
  // 2px lines (primary above, secondary below) in the middle, the secondary % and reset clock on
  // the right. The service icon is drawn by `ServiceCell`. Compact only.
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

<div class="tr">
  <span class="p">{pShown}%</span>
  <span class="r">{formatClock(primaryResetMs)}</span>
  <div class="lines">
    <div class="line"><div class="fill p" style="width:{pShown}%"></div></div>
    {#if hasSecondary}
      <div class="line"><div class="fill s" style="width:{sShown}%"></div></div>
    {/if}
  </div>
  {#if hasSecondary}
    <span class="s">{sShown}%</span>
    <span class="r">{formatClock(secondaryResetMs)}</span>
  {/if}
</div>

<style>
  .tr {
    display: flex;
    align-items: center;
    gap: 5px;
    min-height: 20px;
    white-space: nowrap;
  }
  .lines {
    display: flex;
    flex-direction: column;
    gap: 3px;
    width: 40px;
    flex-shrink: 0;
  }
  .line {
    height: 2px;
    background: rgb(var(--track));
  }
  .fill {
    height: 100%;
    transition: width 0.4s cubic-bezier(0.1, 0.8, 0.3, 1);
  }
  .fill.p {
    background: rgb(var(--m1));
  }
  .fill.s {
    background: rgb(var(--m2));
  }
  .p {
    min-width: 3.1ch;
    text-align: right;
    font-size: calc(0.78rem * var(--widget-font-scale, 1));
    font-weight: 800;
    color: rgb(var(--fg));
    font-variant-numeric: tabular-nums;
  }
  .s {
    min-width: 3.1ch;
    text-align: right;
    font-size: calc(0.68rem * var(--widget-font-scale, 1));
    font-weight: 700;
    color: rgb(var(--m2));
    font-variant-numeric: tabular-nums;
  }
  .r {
    min-width: 0;
    text-align: left;
    font-size: calc(0.58rem * var(--widget-font-scale, 1));
    font-weight: 400;
    color: rgb(var(--fg-muted));
  }
</style>

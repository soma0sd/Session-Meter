<script lang="ts">
  import { shownPct, type WidgetStyleProps } from "./types";

  // Two thin bars, one per window, each with its window name before and its value after.
  let {
    displayMode,
    primaryPct,
    secondaryPct,
    hasSecondary = true,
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
  {#if hasSecondary}
    <span class="k">{secondaryLabel}</span>
    <div class="bar"><div class="fill s" style="width:{sShown}%"></div></div>
    <span class="v s">{sShown}%</span>
  {/if}
</div>

<style>
  .tb {
    display: grid;
    grid-template-columns: auto 80px auto;
    gap: 4px 7px;
    align-items: center;
    white-space: nowrap;
  }
  .k {
    font-size: 0.68rem;
    color: rgb(var(--fg-muted));
  }
  .v {
    font-size: 0.72rem;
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
    height: 6px;
    border-radius: 3px;
    background: rgb(var(--track));
    overflow: hidden;
  }
  .fill {
    height: 100%;
    border-radius: 3px;
    transition: width 0.4s cubic-bezier(0.1, 0.8, 0.3, 1);
  }
  .fill.p {
    background: rgb(var(--m1));
  }
  .fill.s {
    background: rgb(var(--m2));
  }
</style>

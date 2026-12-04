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
  }: WidgetStyleProps = $props();

  const pShown = $derived(shownPct(primaryPct, displayMode));
  const sShown = $derived(shownPct(secondaryPct, displayMode));
</script>

<div class="no">
  <div class="row">
    <span class="p">{pShown}%</span>
    {#if hasSecondary}
      <span class="s">{sShown}%</span>
    {/if}
    <span class="reset">{formatClock(primaryResetMs)}</span>
  </div>
  <div class="line"><div class="fill" style="width:{pShown}%"></div></div>
</div>

<style>
  .no {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 90px;
  }
  .row {
    display: flex;
    align-items: baseline;
    gap: 8px;
    white-space: nowrap;
  }
  .p {
    font-size: 1rem;
    font-weight: 800;
    color: rgb(var(--m1));
    font-variant-numeric: tabular-nums;
  }
  .s {
    font-size: 0.76rem;
    font-weight: 700;
    color: rgb(var(--m2));
    font-variant-numeric: tabular-nums;
  }
  .reset {
    margin-left: auto;
    font-size: 0.62rem;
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

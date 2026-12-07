<script lang="ts">
  import { formatClock } from "../countdown";
  import { shownPct, type WidgetStyleProps } from "./types";

  // Smallest ring: primary % in the middle of a 28px ring, the secondary window as a thin outer
  // ring, the reset clock beside it. Compact only.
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

<div class="rd">
  <div class="wrap">
    <svg viewBox="0 0 100 100">
      {#if hasSecondary}
        <circle class="track" cx="50" cy="50" r="46" stroke-width="7" />
        <circle class="s" cx="50" cy="50" r="46" stroke-width="7" pathLength="100" stroke-dasharray="100" stroke-dashoffset={100 - sShown} transform="rotate(-90 50 50)" />
      {/if}
      <circle class="track" cx="50" cy="50" r="32" stroke-width="12" />
      <circle class="p" cx="50" cy="50" r="32" stroke-width="12" pathLength="100" stroke-dasharray="100" stroke-dashoffset={100 - pShown} transform="rotate(-90 50 50)" />
    </svg>
    <span class="num" class:full={pShown === 100}>{pShown}</span>
  </div>
  <div class="resets">
    <span class="reset p">{formatClock(primaryResetMs)}</span>
    {#if hasSecondary}
      <span class="reset s">{formatClock(secondaryResetMs)}</span>
    {/if}
  </div>
</div>

<style>
  .rd {
    display: flex;
    align-items: center;
    gap: 5px;
  }
  .resets {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .reset.p {
    color: rgb(var(--m1) / 0.85);
  }
  .reset.s {
    color: rgb(var(--m2) / 0.85);
  }
  .wrap {
    position: relative;
    width: 28px;
    height: 28px;
    flex-shrink: 0;
  }
  svg {
    width: 100%;
    height: 100%;
  }
  circle {
    fill: none;
    stroke-linecap: round;
    transition: stroke-dashoffset 0.4s cubic-bezier(0.1, 0.8, 0.3, 1);
  }
  .track {
    stroke: rgb(var(--track));
  }
  circle.p {
    stroke: rgb(var(--m1));
  }
  circle.s {
    stroke: rgb(var(--m2));
  }
  .num {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    /* Keep all digits inside the inner ring at the largest scale. */
    font-size: min(calc(0.6rem * var(--widget-font-scale, 1)), 0.66rem);
    font-weight: 800;
    color: rgb(var(--fg));
    font-variant-numeric: tabular-nums;
  }
  .num.full {
    font-size: min(calc(0.6rem * var(--widget-font-scale, 1)), 0.47rem);
  }
  .reset {
    font-size: calc(0.58rem * var(--widget-font-scale, 1));
    color: rgb(var(--fg-muted));
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
</style>

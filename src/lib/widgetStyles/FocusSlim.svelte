<script lang="ts">
  import { formatClock } from "../countdown";
  import { shownPct, type WidgetStyleProps } from "./types";
  import InfoGrid from "./InfoGrid.svelte";

  let {
    variant,
    displayMode,
    primaryPct,
    secondaryPct,
    hasSecondary = true,
    primaryResetMs,
    secondaryResetMs,
    primaryLabel,
    secondaryLabel,
  }: WidgetStyleProps = $props();

  // The fill (and the number) follow the remaining/used toggle.
  const pShown = $derived(shownPct(primaryPct, displayMode));
  const sShown = $derived(shownPct(secondaryPct, displayMode));
</script>

{#if variant === "detailed"}
  <div class="fs">
    <div class="metric">
      <div class="head">
        <span class="label">{primaryLabel}</span>
        <span class="val p">{pShown}%</span>
      </div>
      <div class="bar thick"><div class="fill p" style="width:{pShown}%"></div></div>
    </div>
    {#if hasSecondary}
      <div class="metric">
        <div class="head">
          <span class="label sub">{secondaryLabel}</span>
          <span class="val s">{sShown}%</span>
        </div>
        <div class="bar thin"><div class="fill s" style="width:{sShown}%"></div></div>
      </div>
    {/if}
    <InfoGrid {primaryLabel} {secondaryLabel} {pShown} {sShown} {hasSecondary} {primaryResetMs} {secondaryResetMs} />
  </div>
{:else}
  <div class="fs compact">
    <div class="crow">
      <span class="label">{primaryLabel}</span>
      <span class="rgrp">
        <span class="reset">{formatClock(primaryResetMs)}</span>
        <span class="val p">{pShown}%</span>
      </span>
    </div>
    <div class="bar thick"><div class="fill p" style="width:{pShown}%"></div></div>
    {#if hasSecondary}
      <div class="srow">
        <span class="slabel">{secondaryLabel}</span>
        <div class="bar thin grow"><div class="fill s" style="width:{sShown}%"></div></div>
        <span class="reset">{formatClock(secondaryResetMs)}</span>
        <span class="val s">{sShown}%</span>
      </div>
    {/if}
  </div>
{/if}

<style>
  .fs {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .fs.compact {
    gap: 2px;
  }
  .rgrp {
    display: inline-flex;
    align-items: baseline;
    gap: 6px;
  }
  .metric {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .head,
  .crow {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 8px;
    white-space: nowrap;
  }
  .label {
    font-size: calc(0.75rem * var(--widget-font-scale, 1));
    color: rgb(var(--fg));
    white-space: var(--widget-label-wrap, nowrap);
  }
  .label.sub {
    font-size: calc(0.7rem * var(--widget-font-scale, 1));
    color: rgb(var(--fg-muted));
  }
  .val {
    font-weight: 700;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .val.p {
    color: rgb(var(--m1));
    font-size: calc(13px * var(--widget-font-scale, 1));
  }
  .val.s {
    color: rgb(var(--m2));
    font-size: calc(0.82rem * var(--widget-font-scale, 1));
  }
  /* Compact secondary row: window name, thin bar, value. */
  .srow {
    display: flex;
    align-items: center;
    gap: 5px;
    white-space: nowrap;
  }
  .slabel {
    font-size: calc(0.6rem * var(--widget-font-scale, 1));
    color: rgb(var(--fg-muted));
    white-space: var(--widget-label-wrap, nowrap);
  }
  .srow .val.s {
    font-size: calc(0.68rem * var(--widget-font-scale, 1));
  }
  .bar.grow {
    flex: 1;
    min-width: 40px;
  }
  .bar {
    border-radius: 5px;
    background: rgb(var(--track));
    overflow: hidden;
  }
  .bar.thick {
    height: 6px;
  }
  .bar.thin {
    height: 3px;
  }
  .fill {
    height: 100%;
    border-radius: 5px;
    transition: width 0.4s cubic-bezier(0.1, 0.8, 0.3, 1);
  }
  .fill.p {
    background: linear-gradient(90deg, rgb(var(--m1) / 0.85), rgb(var(--m1)));
    box-shadow: 0 0 8px rgb(var(--m1) / 0.4);
  }
  .fill.s {
    background: rgb(var(--m2));
  }
  .reset {
    font-size: calc(0.6rem * var(--widget-font-scale, 1));
    color: rgb(var(--fg-muted));
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
</style>

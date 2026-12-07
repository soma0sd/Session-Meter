<script lang="ts">
  import { formatClock } from "../countdown";
  import { shownPct, type WidgetStyleProps } from "./types";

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
  const clamp = (v: number) => Math.max(0, Math.min(100, v));
</script>

<div class="vp compact">
  <div class="pillars">
    <div class="pillar primary"><div class="fill p" style="height:{clamp(pShown)}%"></div></div>
    {#if hasSecondary}
      <div class="pillar secondary"><div class="fill s" style="height:{clamp(sShown)}%"></div></div>
    {/if}
  </div>

  <div class="side">
    <span class="sp">{pShown}%</span>
    {#if hasSecondary}
      <span class="ss">{sShown}%</span>
    {/if}
    <span class="rst p">{formatClock(primaryResetMs)}</span>
    {#if hasSecondary}
      <span class="rst s">{formatClock(secondaryResetMs)}</span>
    {/if}
  </div>
</div>

<style>
  .vp {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .vp.compact {
    gap: 6px;
  }
  .pillars {
    display: flex;
    align-items: flex-end;
    gap: 8px;
    height: 82px;
    flex-shrink: 0;
  }
  .vp.compact .pillars {
    height: 40px;
    gap: 4px;
  }
  .pillar {
    position: relative;
    background: rgb(var(--track));
    border-radius: 7px;
    overflow: hidden;
  }
  .pillar.primary {
    width: 14px;
    height: 100%;
  }
  .pillar.secondary {
    width: 9px;
    height: 100%;
    border-radius: 5px;
  }
  .vp.compact .pillar.primary {
    width: 8px;
  }
  .vp.compact .pillar.secondary {
    width: 5px;
  }
  .fill {
    position: absolute;
    bottom: 0;
    left: 0;
    width: 100%;
    border-radius: inherit;
    transition: height 0.4s cubic-bezier(0.1, 0.8, 0.3, 1);
  }
  .fill.p {
    background: linear-gradient(to top, rgb(var(--m1) / 0.8), rgb(var(--m1)));
    box-shadow: 0 0 8px rgb(var(--m1) / 0.4);
  }
  .fill.s {
    background: rgb(var(--m2));
  }
  .side {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 1px;
  }
  .sp {
    font-size: calc(1rem * var(--widget-font-scale, 1));
    font-weight: 800;
    line-height: 1.1;
    color: rgb(var(--m1));
    font-variant-numeric: tabular-nums;
  }
  .ss {
    font-size: calc(0.72rem * var(--widget-font-scale, 1));
    font-weight: 700;
    line-height: 1.1;
    color: rgb(var(--m2));
    font-variant-numeric: tabular-nums;
  }
  .rst.p {
    color: rgb(var(--m1) / 0.85);
  }
  .rst.s {
    color: rgb(var(--m2) / 0.85);
  }
  .rst {
    font-size: calc(0.58rem * var(--widget-font-scale, 1));
    color: rgb(var(--fg-muted));
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
</style>

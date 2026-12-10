<script lang="ts">
  import { formatClock } from "../../countdown";
  import type { UsageSnapshot } from "../../ipc";
  import ServiceIcon from "../ServiceIcon.svelte";
  import UsageStatus from "../../UsageStatus.svelte";
  import { shownPct, type DisplayMode } from "../types";
  import { toUnits } from "./pairs";

  // Placement layout "stack-mini": one 17px row per service (Antigravity: per model group) in
  // placement order. Each row: service icon, a bar for the primary window with a hairline for the
  // secondary one, then both readouts with their own reset clocks.
  let {
    cells,
    now,
    displayMode,
    columns = 1,
  }: {
    cells: Array<{ service: string; snap: UsageSnapshot | null }>;
    now: number;
    displayMode: DisplayMode;
    columns?: number;
  } = $props();

  const units = $derived(toUnits(cells));
  const resetMs = (iso: string) => Math.max(0, Date.parse(iso) - now);
</script>

<div class="sm" style="--cols: {Math.max(1, Math.min(columns, units.length))}">
  {#each units as u (u.id)}
    <div class="row" style="--m1: {u.m1}; --m2: {u.m2};" title={u.name}>
      <ServiceIcon icon={u.icon} name={u.name} size={11} />
      {#if u.primary}
        {@const p = shownPct(u.primary.utilization, displayMode)}
        <div class="bars">
          <div class="bar"><div class="fill p" style="width:{p}%"></div></div>
          {#if u.secondary}
            <div class="hair"><div class="fill s" style="width:{shownPct(u.secondary.utilization, displayMode)}%"></div></div>
          {/if}
        </div>
        <span class="pv">{p}%</span>
        <span class="rs">{formatClock(resetMs(u.primary.resetsAt))}</span>
        {#if u.secondary}
          <span class="sv">{shownPct(u.secondary.utilization, displayMode)}%</span>
          <span class="rs">{formatClock(resetMs(u.secondary.resetsAt))}</span>
        {/if}
      {:else if u.status && u.status !== "ok"}
        <div class="status"><UsageStatus service={u.service} status={u.status} /></div>
      {/if}
    </div>
  {/each}
</div>

<style>
  .sm {
    display: grid;
    grid-template-columns: repeat(var(--cols), auto);
    column-gap: 14px;
    justify-content: start;
    padding: 3px 8px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 5px;
    min-height: 17px;
    white-space: nowrap;
  }
  .status { font-size: 0.7rem; }
  .bars {
    display: flex;
    flex-direction: column;
    gap: 2px;
    width: 40px;
    flex: none;
  }
  .bar {
    height: 4px;
    border-radius: 2px;
    background: rgb(var(--track));
    overflow: hidden;
  }
  .hair {
    height: 1px;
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
  .pv {
    min-width: 3.1ch;
    text-align: right;
    font-size: 0.78rem;
    font-weight: 800;
    color: rgb(var(--fg));
    font-variant-numeric: tabular-nums;
  }
  .sv {
    min-width: 3.1ch;
    text-align: right;
    font-size: 0.68rem;
    font-weight: 700;
    color: rgb(var(--m2));
    font-variant-numeric: tabular-nums;
  }
  .rs {
    font-size: 0.58rem;
    color: rgb(var(--fg-muted));
    font-variant-numeric: tabular-nums;
  }
</style>

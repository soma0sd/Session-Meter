<script lang="ts">
  import { formatClock } from "../../countdown";
  import type { UsageSnapshot } from "../../ipc";
  import ServiceIcon from "../ServiceIcon.svelte";
  import UsageStatus from "../../UsageStatus.svelte";
  import { shownPct, type DisplayMode } from "../types";
  import { toUnits } from "./pairs";

  // Placement layout "ring-row": a double ring per service (Antigravity: per model group) side
  // by side, outer = primary window, inner = secondary, the primary % in the middle and the two
  // reset clocks beneath.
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

  const SIZE = 28;
  const C = SIZE / 2;
  const R1 = C - 2;
  const R2 = R1 - 5;
  const L1 = 2 * Math.PI * R1;
  const L2 = 2 * Math.PI * R2;

  const units = $derived(toUnits(cells));
  const resetMs = (iso: string) => Math.max(0, Date.parse(iso) - now);
</script>

<div class="rr" style="--cols: {Math.max(1, Math.min(columns, units.length))}">
  {#each units as u (u.id)}
    <div class="unit" style="--m1: {u.m1}; --m2: {u.m2};" title={u.name}>
      <ServiceIcon icon={u.icon} name={u.name} size={11} />
      {#if u.primary}
        {@const p = shownPct(u.primary.utilization, displayMode)}
        <div class="ring">
          <svg width={SIZE} height={SIZE} viewBox="0 0 {SIZE} {SIZE}" aria-hidden="true">
            <g transform="rotate(-90 {C} {C})" fill="none">
              <circle cx={C} cy={C} r={R1} class="track" stroke-width="3" />
              <circle cx={C} cy={C} r={R1} class="p" stroke-width="3" stroke-linecap="round" stroke-dasharray={L1} stroke-dashoffset={L1 * (1 - p / 100)} />
              {#if u.secondary}
                <circle cx={C} cy={C} r={R2} class="track" stroke-width="2" />
                <circle cx={C} cy={C} r={R2} class="s" stroke-width="2" stroke-linecap="round" stroke-dasharray={L2} stroke-dashoffset={L2 * (1 - shownPct(u.secondary.utilization, displayMode) / 100)} />
              {/if}
            </g>
          </svg>
          <span class="num" class:full={p === 100}>{p}</span>
        </div>
        <span class="rs p">{formatClock(resetMs(u.primary.resetsAt))}</span>
        {#if u.secondary}
          <span class="rs s">{formatClock(resetMs(u.secondary.resetsAt))}</span>
        {/if}
      {:else if u.status && u.status !== "ok"}
        <div class="status"><UsageStatus service={u.service} status={u.status} /></div>
      {/if}
    </div>
  {/each}
</div>

<style>
  .rr {
    display: grid;
    grid-template-columns: repeat(var(--cols), auto);
    gap: 6px 10px;
    justify-content: start;
    padding: 5px 9px;
  }
  .unit {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 1px;
  }
  .status { font-size: 0.7rem; }
  .ring {
    position: relative;
    width: 28px;
    height: 28px;
  }
  svg {
    position: absolute;
    inset: 0;
  }
  .track {
    stroke: rgb(var(--track));
  }
  circle.p {
    stroke: rgb(var(--m1));
    transition: stroke-dashoffset 0.4s cubic-bezier(0.1, 0.8, 0.3, 1);
  }
  circle.s {
    stroke: rgb(var(--m2));
    transition: stroke-dashoffset 0.4s cubic-bezier(0.1, 0.8, 0.3, 1);
  }
  .num {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    font-size: 0.6rem;
    font-weight: 800;
    color: rgb(var(--fg));
    font-variant-numeric: tabular-nums;
  }
  .num.full {
    font-size: 0.37rem;
  }
  .rs {
    font-size: 0.56rem;
    color: rgb(var(--fg-muted));
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .rs.p {
    color: rgb(var(--m1) / 0.9);
  }
  .rs.s {
    color: rgb(var(--m2) / 0.9);
  }
</style>

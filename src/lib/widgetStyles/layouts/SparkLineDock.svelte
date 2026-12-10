<script lang="ts">
  import type { UsageSnapshot } from "../../ipc";
  import ServiceIcon from "../ServiceIcon.svelte";
  import UsageStatus from "../../UsageStatus.svelte";
  import SparkLine from "../SparkLine.svelte";
  import type { DisplayMode } from "../types";
  import type { LayoutUnit } from "./pairs";

  let { units, snapshots, now, displayMode, columns }: {
    units: LayoutUnit[];
    snapshots: Record<string, UsageSnapshot | null>;
    now: number;
    displayMode: DisplayMode;
    columns: number;
  } = $props();

  const resetMs = (iso: string) => Math.max(0, Date.parse(iso) - now);
</script>

<div class="sparks" style:--cols={columns}>
  {#each units as unit (unit.id)}
    {@const primary = unit.primary ?? unit.secondary}
    {@const secondary = unit.primary ? unit.secondary : null}
    <div class="unit" style:--m1={unit.m1} style:--m2={unit.m2} title={unit.name}>
      <ServiceIcon icon={unit.icon} name={unit.name} size={11} />
      {#if primary}
        <SparkLine
          variant="compact"
          {displayMode}
          primaryPct={primary.utilization}
          secondaryPct={secondary?.utilization ?? 0}
          hasSecondary={secondary !== null}
          primaryResetMs={resetMs(primary.resetsAt)}
          secondaryResetMs={secondary ? resetMs(secondary.resetsAt) : 0}
          primaryLabel=""
          secondaryLabel=""
          historySource={unit.id === unit.service && unit.primary ? snapshots[unit.service] ?? undefined : undefined} />
      {:else if unit.status && unit.status !== "ok"}
        <div class="status"><UsageStatus service={unit.service} status={unit.status} /></div>
      {/if}
    </div>
  {/each}
</div>

<style>
  .sparks {
    display: grid;
    grid-template-columns: repeat(var(--cols), auto);
    gap: 4px 14px;
    padding: 3px 8px;
  }
  .unit {
    display: flex;
    align-items: center;
    gap: 5px;
  }
  .status { font-size: 0.7rem; }
</style>

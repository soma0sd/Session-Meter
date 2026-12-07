<script lang="ts">
  import { formatClock } from "../countdown";
  import { getHistory, type UsageSnapshot } from "../ipc";
  import { shownPct, type WidgetStyleProps } from "./types";
  import InfoGrid from "./InfoGrid.svelte";

  // Usage trend of the primary window as a line, with the current values and both reset clocks.
  // Until two points exist the line is flat at the current value. Detailed adds the info grid.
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
    historySource,
  }: WidgetStyleProps & {
    historySource?: Pick<UsageSnapshot, "service_id" | "fetched_at" | "primary_key">;
  } = $props();

  let history = $state<number[]>([]);
  $effect(() => {
    history = [];
    if (!historySource) return;
    const { service_id, fetched_at, primary_key } = historySource;
    if (!fetched_at) return;
    const weekly = /weekly|seven_day/.test(primary_key ?? "");
    const spanMs = weekly ? 7 * 86_400_000 : 5 * 3_600_000;
    let cancelled = false;
    void getHistory(weekly ? "7d" : "24h", service_id).then((points) => {
      if (cancelled) return;
      const cutoff = Date.now() - spanMs;
      history = points.flatMap((p) =>
        Date.parse(p.at) >= cutoff && p.five_hour !== null ? [p.five_hour] : [],
      );
    }).catch(() => {});
    return () => { cancelled = true; };
  });

  const pShown = $derived(shownPct(primaryPct, displayMode));
  const sShown = $derived(shownPct(secondaryPct, displayMode));
  const detailed = $derived(variant === "detailed");
  const W = $derived(detailed ? 150 : 56);
  const H = $derived(detailed ? 44 : 16);
  const PAD = 2;

  const series = $derived.by(() => {
    const pts = history.length < 2 ? [pShown, pShown]
      : displayMode === "remaining" ? history : history.map((p) => 100 - p);
    return pts.map((v) => Math.max(0, Math.min(100, v)));
  });
  const coords = $derived(
    series.map((v, i) => {
      const x = PAD + (i / (series.length - 1)) * (W - PAD * 2);
      const y = PAD + (1 - v / 100) * (H - PAD * 2);
      return [x, y] as const;
    }),
  );
  const line = $derived(coords.map(([x, y]) => `${x.toFixed(1)},${y.toFixed(1)}`).join(" "));
  const area = $derived(`${PAD},${H - PAD} ${line} ${W - PAD},${H - PAD}`);
  const last = $derived(coords[coords.length - 1]);
</script>

{#if detailed}
  <div class="sl detailed">
    <div class="head">
      <span class="label">{primaryLabel}</span>
      <span class="val p">{pShown}%</span>
    </div>
    <svg viewBox="0 0 {W} {H}" width={W} height={H} aria-hidden="true">
      <line x1={PAD} x2={W - PAD} y1={H / 2} y2={H / 2} class="mid" />
      <polygon points={area} class="area" />
      <polyline points={line} class="stroke" />
      <circle cx={last[0]} cy={last[1]} r="2.4" class="dot" />
    </svg>
    <InfoGrid {primaryLabel} {secondaryLabel} {pShown} {sShown} {hasSecondary} {primaryResetMs} {secondaryResetMs} />
  </div>
{:else}
  <div class="sl">
    <svg viewBox="0 0 {W} {H}" width={W} height={H} aria-hidden="true">
      <polygon points={area} class="area" />
      <polyline points={line} class="stroke" />
      <circle cx={last[0]} cy={last[1]} r="1.8" class="dot" />
    </svg>
    <div class="col">
      <div class="r1">
        <span class="p">{pShown}%</span>
        <span class="r">{formatClock(primaryResetMs)}</span>
      </div>
      {#if hasSecondary}
        <div class="r1">
          <span class="s">{sShown}%</span>
          <span class="r">{formatClock(secondaryResetMs)}</span>
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .sl {
    display: flex;
    align-items: center;
    gap: 6px;
    white-space: nowrap;
  }
  .sl.detailed {
    flex-direction: column;
    align-items: stretch;
    gap: 5px;
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 8px;
  }
  .label {
    font-size: 0.75rem;
    color: rgb(var(--fg));
  }
  .val {
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }
  .val.p {
    color: rgb(var(--m1));
  }
  svg {
    display: block;
    flex: none;
    overflow: visible;
  }
  .stroke {
    fill: none;
    stroke: rgb(var(--m1));
    stroke-width: 1.5;
    stroke-linejoin: round;
    stroke-linecap: round;
  }
  .area {
    fill: rgb(var(--m1) / 0.2);
    stroke: none;
  }
  .dot {
    fill: rgb(var(--m1));
  }
  .mid {
    stroke: rgb(var(--track));
    stroke-dasharray: 2 3;
  }
  .col {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .r1 {
    display: flex;
    align-items: baseline;
    gap: 4px;
  }
  .p {
    font-size: 0.8rem;
    font-weight: 800;
    color: rgb(var(--m1));
    font-variant-numeric: tabular-nums;
  }
  .s {
    font-size: 0.68rem;
    font-weight: 700;
    color: rgb(var(--m2));
    font-variant-numeric: tabular-nums;
  }
  .r {
    font-size: 0.58rem;
    font-weight: 400;
    color: rgb(var(--fg-muted));
    font-variant-numeric: tabular-nums;
  }
</style>

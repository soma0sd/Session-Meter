<script lang="ts">
  import { t } from "../i18n";
  import type { UsageSnapshot } from "../ipc";
  import { getHistory } from "../ipc";
  import { catalogEntry, type DisplayMode } from "./types";
  import FocusSlim from "./FocusSlim.svelte";
  import DualSemiArc from "./DualSemiArc.svelte";
  import VerticalPillars from "./VerticalPillars.svelte";
  import HexRings from "./HexRings.svelte";
  import InlineChip from "./InlineChip.svelte";
  import TwinBars from "./TwinBars.svelte";
  import RingDot from "./RingDot.svelte";
  import NumberOnly from "./NumberOnly.svelte";
  import BatteryLine from "./BatteryLine.svelte";
  import TickRow from "./TickRow.svelte";
  import SparkLine from "./SparkLine.svelte";

  // Renders one of the widget-style concepts (in its detailed/compact variant) from a
  // usage snapshot. Shared by the live widget and the style-window preview.
  let {
    styleId,
    snapshot,
    now,
    displayMode,
    primaryKeyOverride = null,
    secondaryKeyOverride = null,
  }: {
    styleId: string;
    snapshot: UsageSnapshot;
    now: number;
    displayMode: DisplayMode;
    /** Antigravity-only: show this bucket pair instead of the snapshot's own headline
     *  (five_hour/weekly_primary). Every other caller omits these and gets the default
     *  behavior unchanged. */
    primaryKeyOverride?: string | null;
    secondaryKeyOverride?: string | null;
  } = $props();

  const components = {
    focusSlim: FocusSlim,
    dualSemiArc: DualSemiArc,
    verticalPillars: VerticalPillars,
    hexRings: HexRings,
    inlineChip: InlineChip,
    twinBars: TwinBars,
    ringDot: RingDot,
    batteryLine: BatteryLine,
    tickRow: TickRow,
    sparkLine: SparkLine,
    numberOnly: NumberOnly,
  };

  const entry = $derived(catalogEntry(styleId));
  const Comp = $derived(components[entry.concept]);

  // True when the caller picked a bucket pair itself, which today only the Antigravity widget
  // and its style preview do. `AntigravityPair` titles each group above its readout, so
  // repeating the group in every label ("Gemini 5-hour", "Gemini weekly") says nothing new.
  const groupPicked = $derived(primaryKeyOverride !== null);

  function windowLabel(key: string | null | undefined, fallbackKey: string): string {
    const k = key ?? fallbackKey;
    if (groupPicked) {
      // Name just the window; the switch names the group. Falls through to the full label for
      // an unrecognized key, so a future bucket is still labelled rather than mislabelled.
      const short = $t(k.endsWith("-weekly") ? "bucket.window.weekly" : "bucket.window.5h");
      if (k.endsWith("-weekly") || k.endsWith("-5h")) return short;
    }
    const loc = $t("bucket." + k);
    if (!loc.startsWith("bucket.")) return loc;
    const b = snapshot.buckets.find((x) => x.key === k);
    return b?.label ?? k;
  }

  const primary = $derived(
    (primaryKeyOverride ? snapshot.buckets.find((b) => b.key === primaryKeyOverride) : undefined) ??
      snapshot.five_hour,
  );
  const secondaryKey = $derived(secondaryKeyOverride ?? snapshot.secondary_key);
  const secondary = $derived(
    secondaryKey
      ? snapshot.buckets.find((bucket) => bucket.key === secondaryKey) ?? snapshot.weekly_primary
      : null,
  );
  const primaryPct = $derived(primary ? primary.utilization : 0);
  const secondaryPct = $derived(secondary ? secondary.utilization : 0);
  const primaryResetMs = $derived(
    primary ? Math.max(0, Date.parse(primary.resets_at) - now) : 0,
  );
  const secondaryResetMs = $derived(
    secondary ? Math.max(0, Date.parse(secondary.resets_at) - now) : 0,
  );
  const primaryLabel = $derived(windowLabel(primaryKeyOverride ?? snapshot.primary_key, "five_hour"));
  const secondaryLabel = $derived(windowLabel(secondaryKey, "seven_day"));
  const hasSecondary = $derived(secondary !== null);

  // Trend line (SparkLine only): the primary window's recent history, in the displayed unit.
  // A picked bucket pair (Antigravity groups) has no per-bucket history, so it stays flat.
  let history = $state<number[]>([]);
  const wantsHistory = $derived(entry.concept === "sparkLine" && primaryKeyOverride === null);
  const weeklyPrimary = $derived(/weekly|seven_day/.test(snapshot.primary_key ?? ""));
  $effect(() => {
    snapshot.fetched_at;
    if (!wantsHistory) {
      history = [];
      return;
    }
    const spanMs = weeklyPrimary ? 7 * 86_400_000 : 5 * 3_600_000;
    const range = weeklyPrimary ? "7d" : "24h";
    let cancelled = false;
    void getHistory(range, snapshot.service_id)
      .then((pts) => {
        if (cancelled) return;
        const cutoff = Date.now() - spanMs;
        history = pts.flatMap((p) =>
          Date.parse(p.at) >= cutoff && p.five_hour !== null
            ? [displayMode === "remaining" ? p.five_hour : 100 - p.five_hour]
            : [],
        );
      })
      .catch(() => {
        if (!cancelled) history = [];
      });
    return () => {
      cancelled = true;
    };
  });
</script>

<Comp
  variant={entry.variant}
  {displayMode}
  {primaryPct}
  {secondaryPct}
  {hasSecondary}
  {primaryResetMs}
  {secondaryResetMs}
  {primaryLabel}
  {secondaryLabel}
  {history} />

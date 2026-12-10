// Shared types + catalog for the widget style library. Each "style" is one visual concept in a
// compact variant and, for three of the concepts, also a detailed one (12 in total). The same
// components render both the live desktop widget and the style-window preview, so they take pure
// data props.

export type WidgetVariant = "detailed" | "compact";
export type DisplayMode = "remaining" | "used";

export interface WidgetStyleProps {
  variant: WidgetVariant;
  displayMode: DisplayMode;
  /** Utilization % (0-100, used) of the primary window (Claude: 5-hour). */
  primaryPct: number;
  /** Utilization % (0-100, used) of the secondary window (Claude: weekly). */
  secondaryPct: number;
  /** Whether the snapshot has an actual secondary usage window. Omit for existing callers
   * that always render a pair of windows. */
  hasSecondary?: boolean;
  /** Milliseconds until each window resets (for the countdown labels). */
  primaryResetMs: number;
  secondaryResetMs: number;
  primaryLabel: string;
  secondaryLabel: string;
}

export interface StyleCatalogEntry {
  id: string;
  concept: WidgetConcept;
  variant: WidgetVariant;
  labelKey: string;
}

export type WidgetConcept =
  | "focusSlim"
  | "dualSemiArc"
  | "verticalPillars"
  | "hexRings"
  | "inlineChip"
  | "twinBars"
  | "ringDot"
  | "batteryLine"
  | "tickRow"
  | "sparkLine"
  | "numberOnly";

export const DEFAULT_STYLE = "focus-slim-detailed";
/** Single-line styles that drop the title row: the cell shows `icon + gauge` (see `ServiceCell`). */
const ICON_LINE_STYLES = ["battery-line-compact", "tick-row-compact"];

export const catalog: StyleCatalogEntry[] = [
  { id: "focus-slim-detailed", concept: "focusSlim", variant: "detailed", labelKey: "style.focusSlim.detailed" },
  { id: "focus-slim-compact", concept: "focusSlim", variant: "compact", labelKey: "style.focusSlim.compact" },
  { id: "dual-semi-arc-detailed", concept: "dualSemiArc", variant: "detailed", labelKey: "style.dualSemiArc.detailed" },
  { id: "dual-semi-arc-compact", concept: "dualSemiArc", variant: "compact", labelKey: "style.dualSemiArc.compact" },
  { id: "vertical-pillars-compact", concept: "verticalPillars", variant: "compact", labelKey: "style.verticalPillars.compact" },
  { id: "hex-rings-detailed", concept: "hexRings", variant: "detailed", labelKey: "style.hexRings.detailed" },
  { id: "hex-rings-compact", concept: "hexRings", variant: "compact", labelKey: "style.hexRings.compact" },
  { id: "inline-chip-compact", concept: "inlineChip", variant: "compact", labelKey: "style.inlineChip.compact" },
  { id: "twin-bars-compact", concept: "twinBars", variant: "compact", labelKey: "style.twinBars.compact" },
  { id: "ring-dot-compact", concept: "ringDot", variant: "compact", labelKey: "style.ringDot.compact" },
  { id: "number-only-compact", concept: "numberOnly", variant: "compact", labelKey: "style.numberOnly.compact" },
  { id: "battery-line-compact", concept: "batteryLine", variant: "compact", labelKey: "style.batteryLine.compact" },
  { id: "tick-row-compact", concept: "tickRow", variant: "compact", labelKey: "style.tickRow.compact" },
  { id: "spark-line-detailed", concept: "sparkLine", variant: "detailed", labelKey: "style.sparkLine.detailed" },
  { id: "spark-line-compact", concept: "sparkLine", variant: "compact", labelKey: "style.sparkLine.compact" },
];

/** True for the icon-only single-line styles: the widget drops its header row and the service
 *  names, and shows each service as `icon + gauge` on one line (see `Widget.svelte`). */
export function isIconLine(id: string): boolean {
  return ICON_LINE_STYLES.includes(normalizeStyleId(id));
}

/** Styles removed from the catalog, as [old id prefix, replacement id prefix]; the variant suffix
 *  carries over. Keep in step with `REMOVED_STYLE_PREFIXES` in `src-tauri/src/config.rs`, which
 *  rewrites saved settings the same way. */
const REMOVED_STYLE_PREFIXES: Array<[string, string]> = [
  ["concentric-rings-", "hex-rings-"],
  ["vertical-pillars-detailed", "vertical-pillars-compact"],
  ["segment-battery-", "battery-line-"],
  ["icon-line-", "battery-line-"],
];

/** The current style id for a saved one: itself when it is in the catalog, its successor when it
 *  was removed, otherwise Focus & Slim in the same variant. */
export function normalizeStyleId(id: string): string {
  if (catalog.some((c) => c.id === id)) return id;
  for (const [oldPrefix, newPrefix] of REMOVED_STYLE_PREFIXES) {
    if (id.startsWith(oldPrefix)) {
      const mapped = newPrefix + id.slice(oldPrefix.length);
      if (catalog.some((c) => c.id === mapped)) return mapped;
    }
  }
  return id.endsWith("-compact") ? "focus-slim-compact" : DEFAULT_STYLE;
}

export function catalogEntry(id: string): StyleCatalogEntry {
  const norm = normalizeStyleId(id);
  return catalog.find((c) => c.id === norm) ?? catalog[0];
}

/** Per-service widget metric colours (RGB triplets for `rgb(var(--m1))`), matched to each
 * service's brand: Claude coral/amber, Codex green/blue, Gemini blue/purple, Antigravity IDE
 * teal/violet. */
export const serviceColors: Record<string, { m1: string; m2: string }> = {
  claude: { m1: "217 119 87", m2: "224 164 88" },
  codex: { m1: "16 185 129", m2: "59 130 246" },
  gemini: { m1: "66 133 244", m2: "167 85 247" },
  antigravity_ide: { m1: "20 184 166", m2: "139 92 246" },
  grok: { m1: "148 163 184", m2: "226 232 240" },
};

export function colorsFor(service: string): { m1: string; m2: string } {
  return serviceColors[service] ?? { m1: "124 92 246", m2: "43 108 176" };
}

/** Small brand marks (raw inline SVG, sized for a 13x13 slot) identifying each service at a
 * glance - used in the widget title and the Placement tab's reorder list. Distinct
 * silhouettes: Claude a radial spark, Codex a hexagonal node, Gemini a four-point sparkle,
 * Antigravity an upward chevron (a nod to "anti-gravity"). Shared between `Widget.svelte`
 * and `Style.svelte` so both stay in sync as services are added. */
export const serviceIcons: Record<string, string> = {
  claude: `<svg viewBox="0 0 16 16" width="13" height="13" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><path d="M8 1.7v12.6M1.7 8h12.6M3.5 3.5l9 9M12.5 3.5l-9 9"/></svg>`,
  codex: `<svg viewBox="0 0 16 16" width="13" height="13" fill="none" stroke="currentColor" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round"><path d="M3 4.1 8 1.8l5 2.3v7.8L8 14.2l-5-2.3Z"/><path d="m5.5 6.2 2.5 1.4 2.5-1.4M8 7.6v3"/></svg>`,
  gemini: `<svg viewBox="0 0 16 16" width="13" height="13" fill="currentColor"><path d="M8 1.5Q8 8 14.5 8Q8 8 8 14.5Q8 8 1.5 8Q8 8 8 1.5Z"/></svg>`,
  antigravity_ide: `<svg viewBox="0 0 16 16" width="13" height="13" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M2.2 10.5 8 3.5l5.8 7"/><path d="M4.6 13.2 8 9l3.4 4.2"/></svg>`,
  grok: `<svg viewBox="0 0 16 16" width="13" height="13" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><circle cx="8" cy="8" r="5"/><path d="M2 14 14 2"/></svg>`,
};

export function iconFor(service: string): string {
  return serviceIcons[service] ?? "";
}

/** Colour band by remaining%: <20 danger, <50 warn, else ok. */
export function bandColor(remaining: number): string {
  return remaining < 20
    ? "rgb(var(--danger))"
    : remaining < 50
      ? "rgb(var(--warn))"
      : "rgb(var(--ok))";
}

/** The number shown for a window, per the display mode (used% or remaining%). */
export function shownPct(utilizationPct: number, mode: DisplayMode): number {
  const u = Math.max(0, Math.min(100, Math.round(utilizationPct)));
  return mode === "remaining" ? 100 - u : u;
}

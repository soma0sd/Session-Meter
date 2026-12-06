<script lang="ts">
  import { t } from "../lib/i18n";
  import WidgetStyle from "../lib/widgetStyles/WidgetStyle.svelte";
  import AntigravityPair from "../lib/widgetStyles/AntigravityPair.svelte";
  import ServiceIcon from "../lib/widgetStyles/ServiceIcon.svelte";
  import { DEFAULT_STYLE, catalogEntry, colorsFor, iconFor, isIconLine } from "../lib/widgetStyles/types";
  import type { UsageSnapshot, WidgetConfig } from "../lib/ipc";

  // One service's usage readout: the styled body, or the loading / signed-out / not-running
  // placeholder. Antigravity renders its style once per model group (Gemini, Claude/GPT). A
  // single-service widget window holds exactly one of these; the docked window lays several out
  // in a CSS grid, so the cell must never depend on the window it is in - it only knows its
  // own service.
  const SERVICE_NAMES: Record<string, string> = {
    claude: "Claude",
    codex: "Codex",
    gemini: "Gemini",
    antigravity_ide: "Antigravity",
  };

  let {
    service,
    snap,
    config,
    now,
    titled = false,
    sepLeft = false,
    sepTop = false,
    group = null,
  }: {
    service: string;
    snap: UsageSnapshot | null;
    config: WidgetConfig;
    now: number;
    /** Name the service above the readout. The docked window does (its header names the app);
     *  a single-service window already names the service in its own header. */
    titled?: boolean;
    /** Grid separators, set by the docked window for cells that are not in the first
     *  column / first row. */
    sepLeft?: boolean;
    sepTop?: boolean;
    /** Antigravity placed as two cells: show only this model group ("gemini" or "3p"). */
    group?: "gemini" | "3p" | null;
  } = $props();

  const colors = $derived(colorsFor(service));
  const name = $derived(
    group === "gemini"
      ? $t("widgetStyle.groupGemini")
      : group === "3p"
        ? $t("widgetStyle.groupThirdParty")
        : (SERVICE_NAMES[service] ?? service),
  );
  const icon = $derived(
    iconFor(group === "gemini" ? "gemini" : group === "3p" ? "claude" : service),
  );
  const iconName = $derived(group ? `${SERVICE_NAMES[service] ?? service} · ${name}` : name);
  const isAntigravity = $derived(service === "antigravity_ide");
  const styleId = $derived(config.style || DEFAULT_STYLE);
  const compact = $derived(catalogEntry(styleId).variant === "compact");
  // Icon-only style: the service's icon sits left of its gauge on one line, with no title row.
  const iconLine = $derived(isIconLine(styleId));
</script>

<!-- The metric colours are scoped to the cell (not the document) so the docked window can
     show every service in its own brand colours side by side. -->
<div class="cell" class:titled class:iconLine class:sepLeft class:sepTop title={iconLine ? iconName : undefined} style="--m1: {colors.m1}; --m2: {colors.m2};">
  {#if iconLine}
    <ServiceIcon {icon} name={iconName} size={14} />
  {:else if titled}
    <div class="ctitle">
      {#if compact}
        <ServiceIcon {icon} name={iconName} />
      {:else}
        {#if icon}<span class="svc-icon">{@html icon}</span>{/if}
        <span>{name}</span>
      {/if}
    </div>
  {/if}
  {#if snap === null}
    <div class="empty">{$t("common.loading")}</div>
  {:else if snap.status !== "ok"}
    <div class="empty">
      {snap.status === "unauthorized"
        ? $t("common.sessionExpired")
        : snap.status === "not_running"
          ? $t("common.antigravityNotRunning")
          : snap.status === "error"
            ? $t("common.usageUnavailable")
            : $t("common.notLoggedIn")}
    </div>
  {:else}
    <div class="body">
      {#if group}
        <WidgetStyle
          {styleId}
          snapshot={snap}
          {now}
          displayMode={config.display_mode}
          primaryKeyOverride={`${group}-5h`}
          secondaryKeyOverride={`${group}-weekly`} />
      {:else if isAntigravity}
        <AntigravityPair {styleId} snapshot={snap} {now} displayMode={config.display_mode} />
      {:else}
        <WidgetStyle {styleId} snapshot={snap} {now} displayMode={config.display_mode} />
      {/if}
    </div>
  {/if}
</div>

<style>
  .cell {
    display: flex;
    flex-direction: column;
    /* A grid cell may be narrower than its content once the docked window hits its maximum
       width; clip rather than overflow into the neighbour. */
    min-width: 0;
    overflow: hidden;
  }
  .cell.titled {
    padding: 4px 7px 5px;
  }
  /* Icon-only: icon and readout share one line; the cell is as tall as one gauge. */
  .cell.iconLine {
    flex-direction: row;
    align-items: center;
    gap: 6px;
    padding: 3px 8px;
  }
  .cell.iconLine .body {
    flex: 0 0 auto;
  }
  .cell.iconLine .empty {
    flex: 0 0 auto;
    padding: 0 4px;
  }
  .cell.sepLeft {
    border-left: 1px solid rgb(var(--border));
  }
  .cell.sepTop {
    border-top: 1px solid rgb(var(--border));
  }
  .ctitle {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-bottom: 3px;
    font-size: 0.66rem;
    font-weight: 700;
    letter-spacing: 0.02em;
    color: rgb(var(--fg-muted));
    white-space: nowrap;
  }
  .svc-icon {
    display: inline-flex;
    /* Tinted with the service's brand colour (--m1, set on the cell above). */
    color: rgb(var(--m1));
  }
  .body {
    display: flex;
    flex-direction: column;
    /* Absorbs the slack when the docked grid makes this cell taller than its readout needs
       (rows share the height of the tallest cell), centring the readout instead of leaving
       it pinned under the title. */
    flex: 1 0 auto;
    justify-content: center;
  }
  .empty {
    text-align: center;
    font-size: 0.74rem;
    color: rgb(var(--fg-muted));
    padding: 12px 8px;
    white-space: nowrap;
    /* Same reason as `.body`: centre the message in a cell the grid has made taller. */
    flex: 1 0 auto;
    display: grid;
    place-items: center;
  }
</style>

<script lang="ts">
  import { t } from "../i18n";
  import type { UsageSnapshot } from "../ipc";
  import WidgetStyle from "./WidgetStyle.svelte";
  import ServiceIcon from "./ServiceIcon.svelte";
  import { catalogEntry, iconFor, isIconLine, type DisplayMode } from "./types";

  // Antigravity reports two model groups (Gemini, Claude/GPT), each with a 5-hour and a weekly
  // window. Rather than a switch that shows one group at a time, this renders the chosen style
  // once per group so all four windows are visible together. A compact style puts the two
  // groups side by side, a detailed one stacks them.
  let {
    styleId,
    snapshot,
    now,
    displayMode,
    thumbnail = false,
  }: {
    styleId: string;
    snapshot: UsageSnapshot;
    now: number;
    displayMode: DisplayMode;
    thumbnail?: boolean;
  } = $props();

  const compact = $derived(catalogEntry(styleId).variant === "compact");
  // Icon-only layout: both groups on one line, each named by its icon alone (the name is the
  // tooltip).
  const iconOnly = $derived(isIconLine(styleId));
  const groups = [
    { id: "gemini", name: "widgetStyle.groupGemini", icon: iconFor("gemini") },
    { id: "3p", name: "widgetStyle.groupThirdParty", icon: iconFor("claude") },
  ];
</script>

<div class="pair" class:compact class:iconOnly class:thumbnail>
  {#each groups as g (g.id)}
    <div class="grp" title={iconOnly ? $t(g.name) : undefined}>
      <div class="ghead">
        {#if compact}
          <ServiceIcon icon={g.icon} name={$t(g.name)} size={11} />
        {:else}
          <span class="gicon">{@html g.icon}</span>
          <span>{$t(g.name)}</span>
        {/if}
      </div>
      <WidgetStyle
        {styleId}
        {snapshot}
        {now}
        {displayMode}
        primaryKeyOverride={`${g.id}-5h`}
        secondaryKeyOverride={`${g.id}-weekly`} />
    </div>
  {/each}
</div>

<style>
  .pair {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .pair.compact {
    flex-direction: row;
    align-items: flex-start;
    gap: 12px;
  }
  .pair.iconOnly {
    align-items: center;
    gap: 14px;
  }
  .pair.thumbnail {
    flex-direction: row;
    align-items: flex-start;
    gap: 8px;
  }
  .pair.thumbnail.compact {
    flex-direction: column;
    align-items: center;
    gap: 6px;
  }
  .pair.iconOnly .grp {
    flex-direction: row;
    align-items: center;
    gap: 5px;
  }
  .grp {
    display: flex;
    flex-direction: column;
    gap: 3px;
    min-width: 0;
  }
  .ghead {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 0.64rem;
    font-weight: 700;
    color: rgb(var(--fg-muted));
    white-space: nowrap;
  }
  .gicon {
    display: inline-flex;
  }
  .gicon :global(svg) {
    width: 11px;
    height: 11px;
  }
</style>

<script lang="ts">
  import { onMount, onDestroy, tick } from "svelte";
  import { getCurrentWindow, monitorFromPoint } from "@tauri-apps/api/window";
  import { LogicalSize, PhysicalPosition } from "@tauri-apps/api/dpi";
  import { listen } from "@tauri-apps/api/event";
  import { t } from "../lib/i18n";
  import { initWindow } from "../lib/appinit";
  import { applyTheme, type Theme } from "../lib/theme";
  import {
    getUsage,
    getSettings,
    getDockMembers,
    openSettingsWindow,
    openStatsWindow,
    openStyleWindow,
    setAlwaysOnTop,
    setMoveLock,
    setDockAlwaysOnTop,
    setDockMoveLock,
    openWidgetMenu,
    getUpdateState,
    installUpdate,
    widgetConfig,
    defaultWidgetConfig,
    type UsageSnapshot,
    type Settings,
    type UpdateInfo,
    type WidgetConfig,
  } from "../lib/ipc";
  import ServiceCell from "./ServiceCell.svelte";
  import ServiceIcon from "../lib/widgetStyles/ServiceIcon.svelte";
  import { toUnits } from "../lib/widgetStyles/layouts/pairs";
  import StackMini from "../lib/widgetStyles/layouts/StackMini.svelte";
  import RingRow from "../lib/widgetStyles/layouts/RingRow.svelte";
  import SparkLineDock from "../lib/widgetStyles/layouts/SparkLineDock.svelte";
  import { DEFAULT_STYLE, catalogEntry, colorsFor, iconFor, isIconLine } from "../lib/widgetStyles/types";

  // Below this content width, the tool icons are collapsed into a kebab dropdown so they
  // don't force the widget wider than its content.
  const ICON_ROW_MIN = 208;
  // Gap between the panel and the kebab popover, which is anchored fully outside the panel so
  // opening it never covers the usage readout the widget exists to show.
  const MENU_GAP = 4;
  // Label of the docked group window (`windows::DOCK_LABEL` on the Rust side).
  const DOCK_LABEL = "widget-dock";

  let { preview }: {
    preview?: {
      settings: Settings;
      service: string;
      members?: string[];
      snapshots: Record<string, UsageSnapshot | null>;
      now: number;
    };
  } = $props();

  const SERVICE_NAMES: Record<string, string> = {
    claude: "Claude",
    codex: "Codex",
    gemini: "Gemini",
    antigravity_ide: "Antigravity",
    grok: "Grok",
  };

  // Which service this widget window monitors, derived from its window label
  // ("widget" == claude, "widget-{service}" otherwise).
  function serviceFromLabel(label: string): string {
    if (label === "widget") return "claude";
    if (label.startsWith("widget-")) return label.slice("widget-".length);
    return "claude";
  }

  // Dev/preview overrides (widget.html?service=antigravity_ide, widget.html?mode=dock), mirroring
  // appinit's `?lang=`. Outside Tauri `getCurrentWindow()` throws and every widget would
  // otherwise fall back to Claude, so neither the other services' widgets nor the docked window
  // could be previewed in the browser at all. A deployed window never carries a query string, so
  // this cannot fire in the real app.
  const params = new URLSearchParams(location.search);
  const windowLabel = (() => {
    try {
      return getCurrentWindow().label;
    } catch {
      return "";
    }
  })();
  // Group mode hosts every docked service (see dock.rs).
  const isGroup = $derived(preview ? preview.members !== undefined : params.get("mode") === "dock" || windowLabel === DOCK_LABEL);
  const myService = $derived(isGroup ? "" : preview?.service ?? params.get("service") ?? serviceFromLabel(windowLabel));
  const serviceName = $derived(SERVICE_NAMES[myService] ?? myService);
  const serviceIcon = $derived(iconFor(myService));
  const serviceColors = $derived(isGroup ? null : colorsFor(myService));

  const KEBAB = `<svg viewBox="0 0 16 16" width="14" height="14" fill="currentColor"><circle cx="8" cy="3.4" r="1.35"/><circle cx="8" cy="8" r="1.35"/><circle cx="8" cy="12.6" r="1.35"/></svg>`;
  const PIN = `<svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"><path d="M5 2.5h6M9.2 2.5v4.7l2.3 2.8H4.5L6.8 7.2V2.5M8 10v3.5"/></svg>`;
  const LOCK = `<svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"><rect x="3.5" y="7" width="9" height="6.3" rx="1.2"/><path d="M5.6 7V5.2a2.4 2.4 0 0 1 4.8 0V7"/></svg>`;
  const UNLOCK = `<svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"><rect x="3.5" y="7" width="9" height="6.3" rx="1.2"/><path d="M5.6 7V5.2a2.4 2.4 0 0 1 4.6-0.9"/></svg>`;
  const GEAR = `<svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1 0 2.83 2 2 0 0 1-2.83 0l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-2 2 2 2 0 0 1-2-2v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83 0 2 2 0 0 1 0-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1-2-2 2 2 0 0 1 2-2h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 0-2.83 2 2 0 0 1 2.83 0l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 2-2 2 2 0 0 1 2 2v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 0 2 2 0 0 1 0 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 2 2 2 2 0 0 1-2 2h-.09a1.65 1.65 0 0 0-1.51 1z"/></svg>`;
  const STATS = `<svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M2.2 13.8V2.4M2.2 13.8h11.6M5 11.4V8.4M8 11.4V5.2M11 11.4V6.8"/></svg>`;
  const UPDATE = `<svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M8 2.4v7.4M5.2 7l2.8 2.9L10.8 7M3.4 13.2h9.2"/></svg>`;
  const PALETTE = `<svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"><path d="M8 1.8a6.2 6.2 0 1 0 0 12.4c1 0 1.5-.8 1.5-1.5 0-.9-.8-1.3-.8-2 0-.6.5-1 1.1-1h1.3A2.8 2.8 0 0 0 14.2 7 6.3 6.3 0 0 0 8 1.8Z"/><circle cx="5.4" cy="6.2" r=".9" fill="currentColor" stroke="none"/><circle cx="8" cy="4.9" r=".9" fill="currentColor" stroke="none"/><circle cx="10.6" cy="6.2" r=".9" fill="currentColor" stroke="none"/></svg>`;

  let liveSettings = $state<Settings | null>(null);
  const settings = $derived(preview?.settings ?? liveSettings);
  // Latest snapshot per service. A single-service window only ever fills its own entry; the
  // docked window keeps one per member.
  let liveSnaps = $state<Record<string, UsageSnapshot | null>>({});
  const snaps = $derived(preview?.snapshots ?? liveSnaps);
  // Docked window only: the services it shows, in placement order (Rust decides - see
  // `dock::sync` - so the window and the OS-level show/hide always agree).
  let liveMembers = $state<string[]>([]);
  const members = $derived(preview?.members ?? liveMembers);
  const cells = $derived(isGroup ? members : [myService]);
  const layout = $derived(isGroup ? settings?.dock.layout ?? "grid" : "grid");
  const layoutCells = $derived(members.map((service) => ({ service, snap: snaps[service] ?? null })));
  const displayMode = $derived(members[0] ? cellConfig(members[0]).display_mode : "remaining");
  // Drawable units: Antigravity counts twice (Gemini, Claude/GPT) once it has data.
  const units = $derived(toUnits(layoutCells));
  const singleUnits = $derived([{ id: myService, service: myService }]);
  const columns = $derived(
    isGroup ? Math.max(1, Math.min(settings?.dock.columns ?? 1, Math.max(1, units.length))) : 1,
  );
  // Only ServiceCell layouts use per-service icon-only styles.
  const ultra = $derived(
    layout === "grid" &&
      cells.length > 0 &&
      cells.every((svc) => isIconLine(cellConfig(svc).style || DEFAULT_STYLE)),
  );
  // The docked window never shows a header: its menu opens on right-click.
  const showHeader = $derived(isGroup ? false : !ultra);
  const compactHeader = $derived(catalogEntry(cellConfig(myService).style || DEFAULT_STYLE).variant === "compact");
  // The window-level toggles come from the docked group's own config in group mode, and from
  // the service's widget config otherwise.
  const alwaysOnTop = $derived(
    settings === null
      ? true
      : isGroup
        ? settings.dock.always_on_top
        : widgetConfig(settings, myService).always_on_top,
  );
  const moveLocked = $derived(
    settings === null
      ? false
      : isGroup
        ? settings.dock.move_lock
        : widgetConfig(settings, myService).move_lock,
  );
  const opacity = $derived(
    settings === null
      ? 0.9
      : isGroup
        ? settings.dock.opacity
        : widgetConfig(settings, myService).opacity,
  );
  // An embedded preview scales the whole sample so it can also fit its allotted width.
  const uiScale = $derived(preview ? 1 : (isGroup ? settings?.dock.ui_scale : cellConfig(myService).ui_scale) ?? 1);
  let liveNow = $state(Date.now());
  const now = $derived(preview?.now ?? liveNow);
  let updateInfo = $state<UpdateInfo | null>(null);
  let updating = $state(false);
  let menuOpen = $state(false);
  let menuSide = $state<"up" | "down" | "inside">("down");
  let menuMaxHeight = $state<number | undefined>();
  let menuReady = $state(false);
  let menuButton = $state<HTMLButtonElement | undefined>();
  let menuTopInset = $state(0);
  let contentWidth = $state(0);
  // Show the icon row inline when the content is wide enough; otherwise collapse to a menu.
  // Deliberately a function of the *content* width alone: it must not see the panel width, or
  // the header's own width would feed back into the judgement (see `.content` in the styles).
  const collapsed = $derived(ultra || (contentWidth > 0 && contentWidth < ICON_ROW_MIN));
  const showInlineMenu = $derived(showHeader && !ultra && collapsed);

  let panelEl: HTMLElement | undefined;
  let menuEl = $state<HTMLElement | undefined>(undefined);
  let contentEl: HTMLElement | undefined;
  let ro: ResizeObserver | undefined;
  let timer: number | undefined;
  let unlisteners: Array<() => void> = [];
  let nativeTopInsetPx = 0;
  let fitScheduled = false;
  let fitting = false;
  let fitPending = false;
  let lastSize: [number, number, number] | undefined;
  const loadingSnaps = new Set<string>();

  function cellConfig(service: string): WidgetConfig {
    return settings ? widgetConfig(settings, service) : defaultWidgetConfig();
  }

  function applySettings(s: Settings) {
    liveSettings = s;
    applyTheme(s.theme as Theme);
  }

  // The static "widget" (Claude) window is created by Tauri's builder before `setup()` runs,
  // so its webview can start executing JS before Rust has finished loading settings and
  // `manage()`-ing AppState - an `invoke()` that early fails outright rather than returning
  // stale data. Silently swallowing that failure (the old `catch {}`) left `style` (and
  // everything else `applySettings` sets) stuck at its compile-time default forever. A few
  // quick retries cover that narrow startup window; when the first call already succeeds (the
  // overwhelmingly common case, and always the case for a dynamically-created window like
  // Gemini/Antigravity or the docked one, which only ever get created after setup() finishes),
  // this resolves on the first attempt with no extra cost. Only retries on a thrown error - a
  // call that succeeds with a legitimate "nothing yet" value (e.g. `getUsage` returning null) is
  // not retried, since that's a normal state, not a failure.
  async function retryInvoke<T>(fn: () => Promise<T>, attempts = 5, delayMs = 150): Promise<T | undefined> {
    for (let i = 0; i < attempts; i++) {
      try {
        return await fn();
      } catch {
        if (i < attempts - 1) await new Promise((r) => setTimeout(r, delayMs));
      }
    }
    return undefined;
  }

  // Pull the cached snapshot of every listed service this window has not seen yet (a member
  // that just joined the docked window, say). Later updates arrive over `usage://updated`.
  async function loadSnaps(list: string[]) {
    await Promise.all(list.map(async (svc) => {
      if (svc in snaps || loadingSnaps.has(svc)) return;
      loadingSnaps.add(svc);
      try {
        const s = await retryInvoke(() => getUsage(svc));
        if (s !== undefined && !(svc in liveSnaps)) liveSnaps = { ...liveSnaps, [svc]: s };
      } finally {
        loadingSnaps.delete(svc);
      }
    }));
  }

  async function fitWindow() {
    if (!panelEl) return;
    // The threshold is in unzoomed CSS pixels. Both the content and tools scale together.
    if (showHeader && contentEl) {
      let width = preview ? contentEl.offsetWidth : Math.ceil(contentEl.getBoundingClientRect().width / uiScale);
      if (!preview && uiScale !== 1 && Math.abs(width - ICON_ROW_MIN) <= 2) {
        // Fractional font and border rounding can move the width across the threshold.
        const zoom = panelEl.style.zoom;
        panelEl.style.zoom = "1";
        width = Math.ceil(contentEl.getBoundingClientRect().width);
        panelEl.style.zoom = zoom;
      }
      contentWidth = width;
    }
    if (preview) return;
    const rect = panelEl.getBoundingClientRect();
    const panelW = Math.ceil(rect.width);
    const panelH = Math.ceil(rect.height);
    if (panelW <= 0 || panelH <= 0) return;

    const popover = menuOpen ? menuEl : undefined;
    // DOM rectangles already include uiScale. Only the monitor and position use physical pixels.
    const scale = window.devicePixelRatio || 1;
    try {
      const win = getCurrentWindow();
      let inset = 0;
      let height = panelH;
      if (popover) {
        const position = await win.outerPosition();
        const panelY = position.y + nativeTopInsetPx;
        const monitor = await monitorFromPoint(position.x + panelW * scale / 2, panelY + panelH * scale / 2);
        if (!menuOpen || menuEl !== popover) return;
        menuSide = "down";
        menuMaxHeight = undefined;
        if (monitor) {
          const area = monitor.workArea;
          const border = getComputedStyle(panelEl);
          // Absolute offsets start at the padding edge. Account for the snapped border widths.
          const gapAbove = (MENU_GAP + 1 - parseFloat(border.borderTopWidth)) * uiScale;
          const gapBelow = (MENU_GAP + 1 - parseFloat(border.borderBottomWidth)) * uiScale;
          const above = Math.floor((panelY - area.position.y) / scale) - gapAbove;
          const below = Math.floor((area.position.y + area.size.height - panelY) / scale) - rect.height - gapBelow;
          const desired = Math.max(
            popover.getBoundingClientRect().height,
            (popover.scrollHeight + popover.offsetHeight - popover.clientHeight) * uiScale,
          );
          if (desired > below && above > below) menuSide = "up";
          const available = menuSide === "up" ? above : below;
          if (desired > available) {
            if (available < 60) menuSide = "inside";
            else menuMaxHeight = Math.floor(available / uiScale);
          }
        }
        await tick();
        if (!menuOpen || menuEl !== popover) return;
        // Measure the actual edges after layout, including the scaled gap and rounded borders.
        const menuRect = popover.getBoundingClientRect();
        if (menuSide === "up") {
          inset = Math.ceil(rect.top - menuRect.top);
          height += inset;
        } else if (menuSide === "down") {
          height = Math.ceil(menuRect.bottom - rect.top);
        }
      }
      const nextInset = Math.round(inset * scale);
      if (nextInset !== nativeTopInsetPx) {
        // Shrink before restoring the origin, so the bounds watchdog sees the panel
        // at its normal size. On open, move first and grow into the free space.
        if (nextInset < nativeTopInsetPx) {
          await win.setSize(new LogicalSize(panelW, panelH));
          lastSize = [panelW, panelH, scale];
        }
        const position = await win.outerPosition();
        await win.setPosition(new PhysicalPosition(position.x, position.y + nativeTopInsetPx - nextInset));
        nativeTopInsetPx = nextInset;
      }
      menuTopInset = inset;
      if (!lastSize || lastSize[0] !== panelW || lastSize[1] !== height || lastSize[2] !== scale) {
        await win.setSize(new LogicalSize(panelW, height));
        lastSize = [panelW, height, scale];
      }
    } catch {
      /* Browser preview has no native window to fit. */
    } finally {
      if (popover && menuEl === popover && menuOpen) menuReady = true;
    }
  }

  function requestFit() {
    fitPending = true;
    if (fitScheduled || fitting) return;
    fitScheduled = true;
    queueMicrotask(() => {
      fitScheduled = false;
      if (!fitPending) return;
      fitting = true;
      fitPending = false;
      void fitWindow().finally(() => {
        fitting = false;
        if (fitPending) requestFit();
      });
    });
  }

  // Close the inline popover when its header or kebab disappears.
  $effect(() => {
    if (!showInlineMenu) menuOpen = false;
  });

  // Re-fit when the header layout or popover visibility changes the visual bounds. Content
  // changes (a style switch, a member joining the grid, a label change) resize the panel
  // itself, which the ResizeObservers below catch.
  $effect(() => {
    menuOpen;
    collapsed;
    columns;
    layout;
    showHeader;
    uiScale;
    requestFit();
  });

  $effect(() => {
    const popover = menuEl;
    if (!popover || !("ResizeObserver" in window)) return;
    const observer = new ResizeObserver(requestFit);
    observer.observe(popover);
    return () => observer.disconnect();
  });

  onMount(async () => {
    if ("ResizeObserver" in window) {
      ro = new ResizeObserver(requestFit);
      if (panelEl) ro.observe(panelEl, { box: "border-box" });
      if (contentEl) ro.observe(contentEl);
    }
    document.fonts.addEventListener("loadingdone", requestFit);
    requestFit();
    if (preview) return;
    void initWindow().then(async (initial) => {
      const current = initial ?? await retryInvoke(() => getSettings());
      if (current && !liveSettings) applySettings(current);
    });
    timer = window.setInterval(() => (liveNow = Date.now()), 1000);
    if (!isGroup) void loadSnaps([myService]);
    let membersChanged = false;
    try {
      unlisteners.push(
        await listen<UsageSnapshot>("usage://updated", (e) => {
          if (isGroup || e.payload.service_id === myService) {
            liveSnaps = { ...liveSnaps, [e.payload.service_id]: e.payload };
          }
        }),
      );
      unlisteners.push(
        await listen<Settings>("settings://changed", (e) => applySettings(e.payload)),
      );
      unlisteners.push(
        await listen<UpdateInfo>("update://available", (e) => (updateInfo = e.payload)),
      );
      if (isGroup) {
        unlisteners.push(
          await listen<string[]>("dock://members", (e) => {
            membersChanged = true;
            liveMembers = e.payload;
            void loadSnaps(e.payload);
          }),
        );
      }
      unlisteners.push(await getCurrentWindow().onScaleChanged(requestFit));
      unlisteners.push(
        await getCurrentWindow().onFocusChanged(({ payload: focused }) => {
          if (!focused) menuOpen = false;
        }),
      );
    } catch {
      /* preview */
    }
    void getUpdateState().then((info) => { if (!updateInfo) updateInfo = info; }).catch(() => {});
    if (isGroup) {
      const initialMembers = await retryInvoke(() => getDockMembers());
      if (initialMembers && !membersChanged) {
        liveMembers = initialMembers;
        void loadSnaps(initialMembers);
      }
    }
  });

  onDestroy(() => {
    if (timer) clearInterval(timer);
    fitPending = false;
    ro?.disconnect();
    document.fonts.removeEventListener("loadingdone", requestFit);
    unlisteners.forEach((u) => u());
  });

  // Optimistic toggles: flip the local copy first so the icon responds at once; the command
  // persists and re-broadcasts `settings://changed`, which re-applies the same value.
  async function toggleAoT() {
    if (!settings) return;
    const next = !alwaysOnTop;
    if (isGroup) settings.dock.always_on_top = next;
    else settings.widgets = { ...settings.widgets, [myService]: { ...widgetConfig(settings, myService), always_on_top: next } };
    try {
      if (isGroup) await setDockAlwaysOnTop(next);
      else await setAlwaysOnTop(myService, next);
    } catch {
      /* preview */
    }
  }

  async function toggleLock() {
    if (!settings) return;
    const next = !moveLocked;
    if (isGroup) settings.dock.move_lock = next;
    else settings.widgets = { ...settings.widgets, [myService]: { ...widgetConfig(settings, myService), move_lock: next } };
    try {
      if (isGroup) await setDockMoveLock(next);
      else await setMoveLock(myService, next);
    } catch {
      /* preview */
    }
  }

  // The whole window - one service's, or the docked group's - is a single OS window, so a
  // native drag moves everything in it together.
  function startDrag(e: PointerEvent) {
    const target = e.target as HTMLElement;
    // A click on the panel background (not a control) closes an open menu and starts a drag.
    if (menuOpen && !target.closest(".menu") && !target.closest(".kebab")) menuOpen = false;
    if (moveLocked || e.button !== 0) return;
    if (target.closest(".menu")) return;
    if (target.closest("button")) return;
    getCurrentWindow()
      .startDragging()
      .catch(() => {});
  }

  function toggleMenu(e: MouseEvent) {
    e.stopPropagation();
    // The one-line layout opens the menu in its own window beside the widget (see
    // `windows::open_widget_menu`), so this window never has to resize for it.
    if (ultra) {
      void openWidgetMenu().catch(() => {});
      return;
    }
    menuReady = false;
    menuOpen = !menuOpen;
  }

  function openContextMenu(event: MouseEvent) {
    if (preview) return;
    event.preventDefault();
    menuOpen = false;
    void openWidgetMenu(true).catch(() => {});
  }

  // Navigation items close the menu; toggle items keep it open so several can be flipped.
  function nav(fn: () => void) {
    menuOpen = false;
    fn();
  }

  async function openSettings() {
    try {
      await openSettingsWindow();
    } catch {
      /* preview */
    }
  }

  async function openStats() {
    try {
      await openStatsWindow();
    } catch {
      /* preview */
    }
  }

  async function openStyle() {
    try {
      await openStyleWindow();
    } catch {
      /* preview */
    }
  }

  async function doUpdate() {
    updating = true;
    try {
      await installUpdate();
    } finally {
      updating = false;
    }
  }
</script>

<svelte:window oncontextmenu={openContextMenu} onkeydown={(event) => {
  if (event.key === "Escape" && menuOpen) {
    menuOpen = false;
    menuButton?.focus();
  }
}} />

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="widget-surface" inert={!!preview} style:padding-top={menuTopInset ? `${menuTopInset}px` : undefined}>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="panel"
    class:group={isGroup}
    class:ultra={ultra && !showHeader}
    bind:this={panelEl}
    style:zoom={uiScale}
    style:--panel-alpha={opacity}
    style:--m1={serviceColors?.m1}
    style:--m2={serviceColors?.m2}
    onpointerdown={startDrag}>
    {#snippet kebabButton()}
      <button
        class="kebab"
        class:on={menuOpen}
        class:alert={ultra && updateInfo?.available}
        bind:this={menuButton}
        title={$t("common.settings")}
        aria-label={$t("common.settings")}
        aria-expanded={menuOpen}
        onclick={toggleMenu}>{@html KEBAB}</button>
    {/snippet}
    {#snippet toolButtons()}
      {#if updateInfo?.available}
        <button
          class="tool update"
          disabled={updating}
          title={$t("widget.update", { version: updateInfo.version })}
          aria-label={$t("widget.update", { version: updateInfo.version })}
          onclick={doUpdate}>{@html UPDATE}</button>
      {/if}
      <button class="tool" title={$t("common.stats")} aria-label={$t("common.stats")} onclick={openStats}>{@html STATS}</button>
      <button class="tool" title={$t("widgetStyle.title")} aria-label={$t("widgetStyle.title")} onclick={openStyle}>{@html PALETTE}</button>
      <button class="tool" title={$t("common.settings")} aria-label={$t("common.settings")} onclick={openSettings}>{@html GEAR}</button>
      <button class="tool" class:active={alwaysOnTop} title={$t("widget.alwaysOnTop")} aria-label={$t("widget.alwaysOnTop")} onclick={toggleAoT}>{@html PIN}</button>
      <button class="tool" class:active={moveLocked} title={$t("widget.moveLock")} aria-label={$t("widget.moveLock")} onclick={toggleLock}>{@html moveLocked ? LOCK : UNLOCK}</button>
    {/snippet}
    {#if showHeader}
      <header>
        <span class="title">
          {#if isGroup}
            <span>{$t("app.name")}</span>
          {:else if compactHeader}
            <ServiceIcon icon={serviceIcon} name={serviceName} />
          {:else}
            {#if serviceIcon}<span class="svc-icon">{@html serviceIcon}</span>{/if}
            <span>{serviceName}</span>
          {/if}
        </span>
        {#if collapsed}
          {@render kebabButton()}
        {:else}
          <div class="tools">{@render toolButtons()}</div>
        {/if}
      </header>
    {/if}

    {#if showInlineMenu && menuOpen}
      <div class="menu" class:up={menuSide === "up"} class:inside={menuSide === "inside"} bind:this={menuEl}
        style:--menu-gap={`${MENU_GAP}px`}
        style:max-height={menuMaxHeight === undefined ? undefined : `${menuMaxHeight}px`}
        style:visibility={menuReady ? undefined : "hidden"}>
        {#if updateInfo?.available}
          <button class="mitem accent" disabled={updating} onclick={() => nav(doUpdate)}>
            {@html UPDATE}<span>{$t("widget.update", { version: updateInfo.version })}</span>
          </button>
        {/if}
        <button class="mitem" class:on={alwaysOnTop} onclick={toggleAoT}>
          {@html PIN}<span>{$t("widget.alwaysOnTop")}</span>
        </button>
        <button class="mitem" class:on={moveLocked} onclick={toggleLock}>
          {@html moveLocked ? LOCK : UNLOCK}<span>{$t("widget.moveLock")}</span>
        </button>
        <button class="mitem" onclick={() => nav(openStyle)}>
          {@html PALETTE}<span>{$t("widgetStyle.title")}</span>
        </button>
        <button class="mitem" onclick={() => nav(openStats)}>
          {@html STATS}<span>{$t("common.stats")}</span>
        </button>
        <button class="mitem" onclick={() => nav(openSettings)}>
          {@html GEAR}<span>{$t("common.settings")}</span>
        </button>
      </div>
    {/if}

    <div class="content" class:grid={isGroup && layout === "grid"} class:ultra
      style:--cols={columns} bind:this={contentEl}>
      {#if cells.length === 0}
        <div class="empty">{$t("common.loading")}</div>
      {:else if layout === "stack-mini"}
        <StackMini cells={layoutCells} {now} {displayMode} {columns} />
      {:else if layout === "ring-row"}
        <RingRow cells={layoutCells} {now} {displayMode} {columns} />
      {:else if layout === "spark-line"}
        <SparkLineDock {units} snapshots={snaps} {now} {displayMode} {columns} />
      {:else}
        {#each isGroup ? units : singleUnits as u, i (u.id)}
          {@const svc = u.service}
          <ServiceCell
            service={svc}
            group={u.id.endsWith(":gemini") ? "gemini" : u.id.endsWith(":3p") ? "3p" : null}
            snap={snaps[svc] ?? null}
            config={cellConfig(svc)}
            {now}
            titled={isGroup}
            sepLeft={isGroup && i % columns !== 0}
            sepTop={isGroup && i >= columns} />
        {/each}
      {/if}
    </div>
    {#if ultra && !isGroup}{@render kebabButton()}{/if}
  </div>
</div>

<style>
  .widget-surface {
    display: block;
  }
  .panel {
    position: relative;
    display: flex;
    flex-direction: column;
    /* Hug the content so the window can shrink to it (set by fitWindow). */
    width: max-content;
    padding: 6px 8px 7px;
    background: rgb(var(--panel));
    opacity: var(--panel-alpha);
    color: rgb(var(--fg));
    border: 1px solid rgb(var(--border));
    border-radius: 12px;
    user-select: none;
    cursor: default;
    overflow: visible;
  }
  /* The docked window: the cells carry their own padding, so the panel only keeps a thin
     frame and the header is inset to line up with the first cell's content. */
  .panel.group {
    padding: 5px 3px 3px;
  }
  .panel.group header {
    padding: 0 6px;
    margin-bottom: 4px;
  }
  /* Icon-only layout: one line, no header; the kebab closes the line and unfolds the tools. */
  .panel.ultra {
    flex-direction: row;
    align-items: center;
    padding: 1px 4px 1px 0;
  }
  .panel.ultra .content {
    align-self: center;
  }
  .panel.ultra .kebab {
    margin-left: 2px;
  }
  .kebab.alert {
    color: rgb(var(--accent));
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 5px;
    white-space: nowrap;
  }
  .title {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 0.74rem;
    font-weight: 700;
    letter-spacing: 0.02em;
    color: rgb(var(--fg-muted));
    white-space: nowrap;
  }
  .svc-icon {
    display: inline-flex;
    /* Tinted with the service's brand colour (--m1, set on the panel for a single service). */
    color: rgb(var(--m1));
  }
  .kebab {
    display: grid;
    place-items: center;
    width: 22px;
    height: 20px;
    padding: 0;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: rgb(var(--fg-muted));
    cursor: default;
    flex-shrink: 0;
  }
  .kebab:hover,
  .kebab.on {
    background: rgb(var(--accent) / 0.14);
    color: rgb(var(--fg));
  }
  .tools {
    display: flex;
    gap: 2px;
    flex-shrink: 0;
  }
  .tool {
    display: grid;
    place-items: center;
    width: 22px;
    height: 20px;
    padding: 0;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: rgb(var(--fg-muted));
    cursor: default;
  }
  .tool:hover {
    background: rgb(var(--accent) / 0.14);
    color: rgb(var(--fg));
  }
  .tool.active {
    color: rgb(var(--accent));
  }
  .tool.update {
    color: rgb(var(--accent));
  }
  .tool.update:disabled {
    opacity: 0.6;
  }
  .menu {
    /* Stay within the panel width so opening the menu cannot push the window sideways. */
    position: absolute;
    z-index: 10;
    top: calc(100% + var(--menu-gap) + 1px);
    left: 0;
    right: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 1px;
    padding: 3px;
    border: 1px solid rgb(var(--border));
    border-radius: 8px;
    background: rgb(var(--panel));
    box-shadow: 0 8px 22px rgb(0 0 0 / 0.22);
  }
  .menu.up {
    top: auto;
    bottom: calc(100% + var(--menu-gap) + 1px);
    box-shadow: 0 -8px 22px rgb(0 0 0 / 0.22);
  }
  .menu.inside {
    top: 0;
    max-height: 100%;
  }
  .mitem {
    display: flex;
    flex-shrink: 0;
    align-items: center;
    gap: 8px;
    padding: 6px 8px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: rgb(var(--fg));
    font-size: 0.76rem;
    text-align: left;
    cursor: default;
    overflow-wrap: anywhere;
  }
  .mitem:hover {
    background: rgb(var(--accent) / 0.14);
  }
  .mitem.on {
    color: rgb(var(--accent));
  }
  .mitem.accent {
    color: rgb(var(--accent));
    font-weight: 600;
  }
  .mitem:disabled {
    opacity: 0.6;
  }
  .content {
    display: flex;
    flex-direction: column;
    /* Root cause of the icon-collapse bug of old: `.panel` is a column flex container, and
       its children default to `align-items: stretch` - so without this, the content would
       stretch to *whatever width `.panel` currently happens to be* (which, before the icon
       row has collapsed, is the wide uncollapsed-header width) instead of its own narrow
       intrinsic width. `fitWindow()` then measures that already-stretched (wide) box,
       `collapsed` computes false again, the header stays wide, and the loop never escapes.
       `align-self: flex-start` + `width: max-content` make this element size to its own
       content regardless of the panel's current width, so the measurement is always genuine.
       Keep it. */
    align-self: flex-start;
    width: max-content;
  }
  .content.grid {
    display: grid;
    /* Every column as wide as the widest cell (a grid sized to its content shares the
       max-content width across `1fr` tracks), every row as tall as the tallest one. */
    grid-template-columns: repeat(var(--cols), minmax(0, 1fr));
    grid-auto-rows: 1fr;
  }
  .content.grid.ultra {
    /* Columns hug their own readout instead of sharing the widest one's width. */
    grid-template-columns: repeat(var(--cols), auto);
    grid-auto-rows: auto;
  }
  .empty {
    text-align: center;
    font-size: 0.74rem;
    color: rgb(var(--fg-muted));
    padding: 12px 8px;
    white-space: nowrap;
  }
</style>

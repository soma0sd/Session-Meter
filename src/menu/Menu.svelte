<script lang="ts">
  import { onMount, onDestroy } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { listen } from "@tauri-apps/api/event";
  import { t } from "../lib/i18n";
  import { initWindow } from "../lib/appinit";
  import {
    openStatsWindow,
    openSettingsWindow,
    openStyleWindow,
    fitTrayMenu,
    getUpdateState,
    installUpdate,
    quitApp,
    getSettings,
    setAlwaysOnTop,
    setMoveLock,
    setDockAlwaysOnTop,
    setDockMoveLock,
    setDockConfig,
    DOCK_LAYOUTS,
    widgetConfig,
    type Settings,
    type UpdateInfo,
  } from "../lib/ipc";

  type Item = { key: string; label: string; action: () => Promise<unknown> };

  const items: Item[] = [
    { key: "style", label: "menu.style", action: openStyleWindow },
    { key: "stats", label: "menu.stats", action: openStatsWindow },
    { key: "settings", label: "menu.settings", action: openSettingsWindow },
  ];

  // Opened from a widget's kebab: the label of that widget window (null for the tray menu). The
  // menu then also offers that widget's always-on-top and move-lock toggles, and no Quit.
  let widgetLabel = $state<string | null>(null);
  let settings = $state<Settings | null>(null);
  const isDock = $derived(widgetLabel === "widget-dock");
  const service = $derived(
    widgetLabel === null || isDock
      ? ""
      : widgetLabel === "widget"
        ? "claude"
        : widgetLabel.replace(/^widget-/, ""),
  );
  const alwaysOnTop = $derived(
    settings === null ? true : isDock ? settings.dock.always_on_top : widgetConfig(settings, service).always_on_top,
  );
  const moveLocked = $derived(
    settings === null ? false : isDock ? settings.dock.move_lock : widgetConfig(settings, service).move_lock,
  );
  const uiScale = $derived(
    !settings || widgetLabel === null ? 1 : isDock ? settings.dock.ui_scale : widgetConfig(settings, service).ui_scale,
  );

  async function toggleAoT() {
    const next = !alwaysOnTop;
    try {
      if (isDock) await setDockAlwaysOnTop(next);
      else await setAlwaysOnTop(service, next);
    } catch (e) {
      console.error(e);
    }
  }

  async function toggleLock() {
    const next = !moveLocked;
    try {
      if (isDock) await setDockMoveLock(next);
      else await setMoveLock(service, next);
    } catch (e) {
      console.error(e);
    }
  }

  let updateInfo = $state<UpdateInfo | null>(null);
  let navEl: HTMLElement | undefined;
  let ro: ResizeObserver | undefined;
  let unlisteners: Array<() => void> = [];
  let measuredHeight = 0;

  // Size the frameless window to the menu content so a conditional update row doesn't leave
  // empty space or clip.
  async function fitHeight() {
    if (!navEl) return;
    const h = Math.ceil(navEl.getBoundingClientRect().height) + 6;
    if (h < 30 || h === measuredHeight) return;
    measuredHeight = h;
    try {
      await fitTrayMenu(h);
    } catch {
      if (measuredHeight === h) measuredHeight = 0;
    }
  }

  onMount(async () => {
    if (navEl && "ResizeObserver" in window) {
      ro = new ResizeObserver(() => void fitHeight());
      ro.observe(navEl);
    }
    void initWindow().then(fitHeight);
    try {
      unlisteners.push(
        await listen<UpdateInfo>("update://available", (e) => (updateInfo = e.payload)),
      );
      unlisteners.push(
        await listen<string | null>("menu://context", (e) => {
          widgetLabel = e.payload;
          void getSettings().then((s) => (settings = s)).catch(() => {});
        }),
      );
      unlisteners.push(await listen<Settings>("settings://changed", (e) => (settings = e.payload)));
    } catch {
      /* preview */
    }
    void getUpdateState().then((info) => { if (!updateInfo) updateInfo = info; }).catch(() => {});
  });

  onDestroy(() => {
    ro?.disconnect();
    unlisteners.forEach((u) => u());
  });

  async function hide() {
    try {
      await getCurrentWindow().hide();
    } catch {
      /* not in Tauri */
    }
  }

  async function run(action: Item["action"]) {
    await hide();
    try {
      await action();
    } catch (e) {
      console.error(e);
    }
  }

  // Hide first, then install (download + install restarts the app).
  async function doUpdate() {
    await hide();
    try {
      await installUpdate();
    } catch (e) {
      console.error(e);
    }
  }

  async function quit() {
    try {
      await quitApp();
    } catch (e) {
      console.error(e);
    }
  }
</script>

<svelte:window onkeydown={(event) => { if (event.key === "Escape") void hide(); }} />
<div class="menu-scroll">
<nav class="menu" bind:this={navEl} style:zoom={uiScale}>
  {#if updateInfo?.available}
    <button class="item update" type="button" onclick={doUpdate}>
      {$t("menu.update", { version: updateInfo.version })}
    </button>
    <div class="sep"></div>
  {/if}
  {#if isDock && settings}
    <div class="layouts" role="group" aria-label={$t("dock.layout.title")}>
      {#each DOCK_LAYOUTS as layout (layout)}
        {@const selected = (settings.dock.layout ?? "grid") === layout}
        <button class="item" class:on={selected} type="button" aria-pressed={selected}
          onclick={() => void run(() => setDockConfig({ layout }))}>
          {$t(`dock.layout.${layout}`)}
        </button>
      {/each}
    </div>
    <div class="sep"></div>
  {/if}
  {#if widgetLabel !== null}
    <button class="item" class:on={alwaysOnTop} type="button" onclick={toggleAoT}>
      {$t("widget.alwaysOnTop")}
    </button>
    <button class="item" class:on={moveLocked} type="button" onclick={toggleLock}>
      {$t("widget.moveLock")}
    </button>
    <div class="sep"></div>
  {/if}
  {#each items as item (item.key)}
    <button class="item" type="button" onclick={() => run(item.action)}>
      {$t(item.label)}
    </button>
  {/each}
  {#if widgetLabel === null}
    <div class="sep"></div>
    <button class="item danger" type="button" onclick={quit}>
      {$t("menu.quit")}
    </button>
  {/if}
</nav>
</div>

<style>
  .menu-scroll {
    height: 100%;
    padding: 3px;
    overflow: auto;
  }
  .menu, .layouts {
    display: flex;
    flex-direction: column;
  }
  .menu {
    padding: 5px;
    background: rgb(var(--panel));
    color: rgb(var(--fg));
    border: 1px solid rgb(var(--border));
    border-radius: 10px;
    box-shadow: 0 10px 30px rgb(0 0 0 / 0.28);
  }
  .item {
    text-align: left;
    padding: 8px 12px;
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: inherit;
    font-size: 0.82rem;
    cursor: default;
    overflow-wrap: anywhere;
    transition: background 0.08s ease;
  }
  .item:hover {
    background: rgb(var(--accent) / 0.16);
  }
  .item.update {
    color: rgb(var(--accent));
    font-weight: 600;
  }
  .item.update:hover {
    background: rgb(var(--accent) / 0.16);
  }
  .item.on {
    color: rgb(var(--accent));
    font-weight: 600;
  }
  .item.danger {
    color: rgb(var(--danger));
  }
  .item.danger:hover {
    background: rgb(var(--danger) / 0.16);
  }
  .sep {
    height: 1px;
    margin: 5px 8px;
    background: rgb(var(--border));
  }
</style>

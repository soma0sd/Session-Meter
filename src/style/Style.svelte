<script lang="ts">
  import { onMount, onDestroy, tick } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { t } from "../lib/i18n";
  import { initWindow } from "../lib/appinit";
  import { applyTheme, type Theme } from "../lib/theme";
  import TitleBar from "../lib/TitleBar.svelte";
  import WidgetStyle from "../lib/widgetStyles/WidgetStyle.svelte";
  import AntigravityPair from "../lib/widgetStyles/AntigravityPair.svelte";
  import { catalog, colorsFor, iconFor, normalizeStyleId } from "../lib/widgetStyles/types";
  import {
    getSettings,
    setSettings,
    getUsage,
    getServicesStatus,
    setWidgetVisible,
    setDockConfig,
    widgetConfig,
    type Settings,
    type UsageSnapshot,
    type ServiceStatus,
    type WidgetConfigPatch,
    type DockConfigPatch,
    type DockLayout,
  } from "../lib/ipc";

  const LAYOUT_TAB = "__layout__";
  const DOCK_LAYOUTS: DockLayout[] = ["grid", "stack-mini", "ring-row"];

  let s = $state<Settings | null>(null);
  let services = $state<ServiceStatus[]>([]);
  let snaps = $state<Record<string, UsageSnapshot | null>>({});
  let now = $state(Date.now());
  let activeService = $state("claude");
  let timer: number | undefined;
  let unlisteners: Array<() => void> = [];

  function placeholder(service: string): UsageSnapshot {
    // Codex names its own windows; every other service falls back to Claude's window keys.
    const codex = service === "codex";
    const resetIn = new Date(Date.now() + 4 * 86_400_000).toISOString();
    return {
      service_id: service,
      five_hour: { remaining: 54, utilization: 46, resets_at: new Date(Date.now() + 2 * 3600_000).toISOString() },
      weekly_primary: { remaining: 35, utilization: 65, resets_at: resetIn },
      primary_key: codex ? "codex-5h" : "five_hour",
      secondary_key: codex ? "codex-weekly" : "seven_day",
      buckets: [],
      organization_name: "",
      account_email: "",
      subscription: "",
      fetched_at: "",
      status: "ok",
    };
  }

  const loggedIn = $derived(services.filter((x) => x.logged_in));

  // Colour the preview + thumbnails to match the active service's brand.
  $effect(() => {
    const c = colorsFor(activeService);
    document.documentElement.style.setProperty("--m1", c.m1);
    document.documentElement.style.setProperty("--m2", c.m2);
  });

  function previewSnap(service: string): UsageSnapshot {
    const snap = snaps[service];
    return snap && snap.status === "ok" ? snap : placeholder(service);
  }

  // Re-read the service list + each service's usage (called on mount, on login/logout, and
  // when the window regains focus, so a service signed in elsewhere shows up here).
  async function refreshServices() {
    try {
      services = await getServicesStatus();
    } catch {
      return;
    }
    const li = services.filter((x) => x.logged_in);
    // The "Placement" pseudo-tab is never a real service id, so it must never be treated as
    // "the active service went away" - otherwise every focus-triggered refresh (see
    // onFocusChanged below) would bounce the user back to the first service tab.
    if (li.length && activeService !== LAYOUT_TAB && !li.some((x) => x.id === activeService)) {
      activeService = li[0].id;
    }
    await Promise.all(li.map(async (svc) => {
      const previous = snaps[svc.id];
      try {
        const u = await getUsage(svc.id);
        if (snaps[svc.id] === previous) snaps = { ...snaps, [svc.id]: u };
      } catch {
        /* preview */
      }
    }));
  }

  // Show the latest saved settings when the window regains focus.
  async function refreshSettings() {
    try {
      s = await getSettings();
    } catch {
      /* preview */
    }
  }

  onMount(async () => {
    void initWindow().then((initial) => { if (initial && !s) s = initial; });
    void refreshServices();
    try {
      unlisteners.push(
        await listen<UsageSnapshot>("usage://updated", (e) => {
          snaps = { ...snaps, [e.payload.service_id]: e.payload };
        }),
      );
      unlisteners.push(await listen<Settings>("settings://changed", (e) => (s = e.payload)));
      unlisteners.push(await listen("session://changed", () => void refreshServices()));
      unlisteners.push(
        await listen<string>("theme://changed", (e) => applyTheme(e.payload as Theme)),
      );
      unlisteners.push(
        await getCurrentWindow().onFocusChanged(({ payload: focused }) => {
          if (focused) {
            void refreshSettings();
            void refreshServices();
          }
        }),
      );
    } catch {
      /* preview */
    }
    timer = window.setInterval(() => (now = Date.now()), 1000);
  });

  onDestroy(() => {
    if (timer) clearInterval(timer);
    unlisteners.forEach((u) => u());
  });

  async function updateWidget(service: string, patch: WidgetConfigPatch) {
    if (!s) return;
    s.widgets = { ...s.widgets, [service]: { ...widgetConfig(s, service), ...patch } };
    try {
      await setSettings({ widgets: { [service]: patch } });
    } catch {
      /* preview */
    }
  }

  // Visibility has a live-window side-effect, so it goes through its own command (not the plain
  // settings save): the command persists it, shows/hides the widget window, and broadcasts
  // settings. Update local state optimistically so the checkbox flips immediately.
  function setWidgetVisibility(service: string, visible: boolean) {
    if (s) s.widgets = { ...s.widgets, [service]: { ...widgetConfig(s, service), visible } };
    void setWidgetVisible(service, visible);
  }

  // Show the saved order followed by any signed-in services that have yet to join the dock.
  const dockOrder = $derived.by(() => {
    const saved = s?.dock.order ?? [];
    return [...saved, ...loggedIn.map((x) => x.id).filter((id) => !saved.includes(id))];
  });

  function saveDock(patch: DockConfigPatch) {
    if (!s) return;
    s = { ...s, dock: { ...s.dock, ...patch } };
    void setDockConfig(patch);
  }

  // A service whose widget currently lives in the docked window (docking on and listed in the
  // order) has no window of its own, so its per-window controls would do nothing.
  function isDockedMember(service: string): boolean {
    return !!s?.dock.enabled && dockOrder.includes(service);
  }

  // Drag-and-drop reordering (native HTML5 DnD - the webview is Chromium-based, so this
  // works the same as in a browser). `dragIndex` is the row being picked up; `overIndex` is
  // whichever row the pointer is currently over, used only to draw the drop-position hint.
  let dragIndex = $state<number | null>(null);
  let overIndex = $state<number | null>(null);

  function onOrderDragStart(e: DragEvent, index: number) {
    if (!s?.dock.enabled) return;
    dragIndex = index;
    e.dataTransfer?.setData("text/plain", String(index));
    if (e.dataTransfer) e.dataTransfer.effectAllowed = "move";
  }

  function onOrderDragOver(e: DragEvent, index: number) {
    if (dragIndex === null) return;
    e.preventDefault(); // required to allow a drop
    overIndex = index;
  }

  function onOrderDrop(e: DragEvent, index: number) {
    e.preventDefault();
    if (dragIndex !== null) moveDockMember(dragIndex, index);
    onOrderDragEnd();
  }

  function moveDockMember(from: number, to: number) {
    if (!s?.dock.enabled || from === to || to < 0 || to >= dockOrder.length) return;
    const arr = [...dockOrder];
    const [moved] = arr.splice(from, 1);
    if (!moved) return;
    arr.splice(to, 0, moved);
    saveDock({ order: arr });
  }

  async function moveWithButton(event: MouseEvent, from: number, to: number) {
    const button = event.currentTarget as HTMLButtonElement;
    const hadFocus = document.activeElement === button;
    moveDockMember(from, to);
    if (hadFocus) {
      await tick();
      button.focus({ preventScroll: true });
    }
  }

  function onOrderDragEnd() {
    dragIndex = null;
    overIndex = null;
  }

  function dockMemberName(id: string): string {
    return services.find((x) => x.id === id)?.name ?? id;
  }
</script>

<div class="win">
  <TitleBar title={$t("widgetStyle.title")} />
  <main>
    {#if s === null}
      <div class="empty">{$t("common.loading")}</div>
    {:else if loggedIn.length === 0}
      <div class="empty">{$t("widgetStyle.noServices")}</div>
    {:else}
      <div class="tabs" role="tablist">
        {#each loggedIn as svc (svc.id)}
          <button
            class="tab"
            class:active={activeService === svc.id}
            role="tab"
            aria-selected={activeService === svc.id}
            onclick={() => (activeService = svc.id)}>{svc.name}</button>
        {/each}
        <button
          class="tab"
          class:active={activeService === LAYOUT_TAB}
          role="tab"
          aria-selected={activeService === LAYOUT_TAB}
          onclick={() => (activeService = LAYOUT_TAB)}>{$t("dock.tabTitle")}</button>
      </div>

      {#if activeService === LAYOUT_TAB}
        {@const dock = s.dock}
        {@const layout = dock.layout ?? "grid"}
        <section class="svc">
          <label class="check">
            <input
              type="checkbox"
              checked={dock.enabled}
              onchange={(e) => saveDock(e.currentTarget.checked ? { enabled: true, order: dockOrder } : { enabled: false })} />
            <span>{$t("dock.enable")}</span>
          </label>

          <fieldset class="layoutOptions" disabled={!dock.enabled}>
            <legend class="flabel">{$t("dock.layout.title")}</legend>
            {#each DOCK_LAYOUTS as option (option)}
              <label class="check">
                <input
                  type="radio"
                  name="dock-layout"
                  value={option}
                  checked={layout === option}
                  onchange={() => saveDock({ layout: option })} />
                <span>{$t(`dock.layout.${option}`)}</span>
              </label>
            {/each}
          </fieldset>

          <p class="hint">{$t("dock.layout.contextMenuHint")}</p>

          <div class="field">
            <span class="flabel">{$t("dock.columns")}</span>
            <div class="toggle">
              <button
                type="button"
                class="tbtn"
                disabled={!dock.enabled || dock.columns <= 1}
                aria-label={$t("dock.columns") + " −"}
                onclick={() => saveDock({ columns: Math.max(1, dock.columns - 1) })}>−</button>
              <span class="stepperVal">{dock.columns}</span>
              <button
                type="button"
                class="tbtn"
                disabled={!dock.enabled || dock.columns >= 6}
                aria-label={$t("dock.columns") + " ＋"}
                onclick={() => saveDock({ columns: Math.min(6, dock.columns + 1) })}>＋</button>
            </div>
          </div>

          <div class="field col">
            <span class="flabel">{$t("dock.order")}</span>
            {#each dockOrder as id, i (id)}
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <div
                class="orderRow"
                class:dragging={dragIndex === i}
                class:dropBefore={overIndex === i && dragIndex !== null && dragIndex > i}
                class:dropAfter={overIndex === i && dragIndex !== null && dragIndex < i}
                draggable={dock.enabled}
                ondragstart={(e) => onOrderDragStart(e, i)}
                ondragover={(e) => onOrderDragOver(e, i)}
                ondrop={(e) => onOrderDrop(e, i)}
                ondragend={onOrderDragEnd}>
                <span class="grip" aria-hidden="true">⠿</span>
                <span class="orderIcon">{@html iconFor(id)}</span>
                <span class="orderName" class:off={!widgetConfig(s, id).visible}>{dockMemberName(id)}</span>
                <label class="orderShow" title={$t("dock.showService", { service: dockMemberName(id) })}>
                  <input
                    type="checkbox"
                    disabled={!dock.enabled}
                    checked={widgetConfig(s, id).visible}
                    aria-label={$t("dock.showService", { service: dockMemberName(id) })}
                    onchange={(e) => setWidgetVisibility(id, e.currentTarget.checked)} />
                  <span>{$t("dock.show")}</span>
                </label>
                <div class="orderActions">
                  <button type="button" class="tbtn" disabled={!dock.enabled} aria-disabled={i === 0}
                    aria-label={$t("dock.moveUp", { service: dockMemberName(id) })}
                    onclick={(event) => void moveWithButton(event, i, i - 1)}>↑</button>
                  <button type="button" class="tbtn" disabled={!dock.enabled} aria-disabled={i === dockOrder.length - 1}
                    aria-label={$t("dock.moveDown", { service: dockMemberName(id) })}
                    onclick={(event) => void moveWithButton(event, i, i + 1)}>↓</button>
                </div>
              </div>
            {/each}
          </div>

          <div class="field">
            <span class="flabel">{$t("widgetStyle.opacity")}</span>
            <input
              type="range"
              min="0.3"
              max="1"
              step="0.05"
              disabled={!dock.enabled}
              value={dock.opacity}
              oninput={(e) => saveDock({ opacity: Number((e.target as HTMLInputElement).value) })} />
            <span class="fval">{Math.round(dock.opacity * 100)}%</span>
          </div>

          {@render fontScaleControl(dock.font_scale, !dock.enabled, (font_scale) => saveDock({ font_scale }))}

          <label class="check">
            <input
              type="checkbox"
              disabled={!dock.enabled}
              checked={dock.always_on_top}
              onchange={(e) => saveDock({ always_on_top: (e.target as HTMLInputElement).checked })} />
            <span>{$t("widget.alwaysOnTop")}</span>
          </label>

          <p class="hint">{$t("dock.hint")}</p>
        </section>
      {/if}

      {#each loggedIn.filter((x) => x.id === activeService) as svc (svc.id)}
        {@const wc = widgetConfig(s, svc.id)}
        {@const docked = isDockedMember(svc.id)}
        {@const fontScale = docked ? s.dock.font_scale : wc.font_scale}
        <section class="svc">
          <div class="previewWrap">
            <div class="previewPanel" style:--widget-font-scale={fontScale}>
              {#if svc.id === "antigravity_ide"}
                <AntigravityPair styleId={wc.style} snapshot={previewSnap(svc.id)} {now} displayMode={wc.display_mode} />
              {:else}
                <WidgetStyle styleId={wc.style} snapshot={previewSnap(svc.id)} {now} displayMode={wc.display_mode} />
              {/if}
            </div>
          </div>

          <div class="field">
            <span class="flabel">{$t("widgetStyle.displayMode")}</span>
            <div class="toggle">
              <button
                type="button"
                class="tbtn"
                class:active={wc.display_mode === "remaining"}
                onclick={() => updateWidget(svc.id, { display_mode: "remaining" })}>
                {$t("widgetStyle.showRemaining")}
              </button>
              <button
                type="button"
                class="tbtn"
                class:active={wc.display_mode === "used"}
                onclick={() => updateWidget(svc.id, { display_mode: "used" })}>
                {$t("widgetStyle.showUsed")}
              </button>
            </div>
          </div>

          <div class="field col">
            <span class="flabel">{$t("widgetStyle.pickStyle")}</span>
            <div class="grid" style:--widget-font-scale={fontScale}>
              {#each catalog as entry (entry.id)}
                <button
                  type="button"
                  class="card"
                  class:selected={normalizeStyleId(wc.style) === entry.id}
                  onclick={() => updateWidget(svc.id, { style: entry.id })}>
                  <div class="thumb">
                    {#if svc.id === "antigravity_ide"}
                      <AntigravityPair styleId={entry.id} snapshot={previewSnap(svc.id)} {now} displayMode={wc.display_mode} />
                    {:else}
                      <WidgetStyle styleId={entry.id} snapshot={previewSnap(svc.id)} {now} displayMode={wc.display_mode} />
                    {/if}
                  </div>
                  <span class="cardlabel">{$t(entry.labelKey)}</span>
                </button>
              {/each}
            </div>
          </div>

          <div class="field">
            <span class="flabel">{$t("widgetStyle.opacity")}</span>
            <input
              type="range"
              min="0.3"
              max="1"
              step="0.05"
              disabled={docked}
              value={wc.opacity}
              oninput={(e) => updateWidget(svc.id, { opacity: Number((e.target as HTMLInputElement).value) })} />
            <span class="fval">{Math.round(wc.opacity * 100)}%</span>
          </div>

          {@render fontScaleControl(fontScale, docked, (font_scale) => updateWidget(svc.id, { font_scale }))}

          <label class="check">
            <input
              type="checkbox"
              checked={wc.visible}
              onchange={(e) => setWidgetVisibility(svc.id, (e.target as HTMLInputElement).checked)} />
            <span>{$t("widgetStyle.showWidget")}</span>
          </label>

          <label class="check">
            <input
              type="checkbox"
              disabled={docked}
              checked={wc.always_on_top}
              onchange={(e) => updateWidget(svc.id, { always_on_top: (e.target as HTMLInputElement).checked })} />
            <span>{$t("widget.alwaysOnTop")}</span>
          </label>

          <p class="hint">{docked ? $t("dock.memberNote") : $t("widget.taskbarHint")}</p>
        </section>
      {/each}
    {/if}
  </main>
</div>

{#snippet fontScaleControl(value: number, disabled: boolean, change: (value: number) => void)}
  {@const percent = `${Math.round(value * 100)}%`}
  <label class="field">
    <span class="flabel">{$t("widgetStyle.fontScale")}</span>
    <input
      type="range"
      min="0.8"
      max="1.5"
      step="0.05"
      {disabled}
      {value}
      aria-valuetext={percent}
      oninput={(e) => change(e.currentTarget.valueAsNumber)} />
    <span class="fval" aria-hidden="true">{percent}</span>
  </label>
{/snippet}

<style>
  .win {
    display: flex;
    flex-direction: column;
    height: 100%;
    background: rgb(var(--bg));
    color: rgb(var(--fg));
  }
  main {
    flex: 1;
    overflow-y: auto;
    padding: 14px 16px 20px;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .empty {
    text-align: center;
    color: rgb(var(--fg-muted));
    padding: 40px 0;
  }
  .tabs {
    display: flex;
    gap: 4px;
    border-bottom: 1px solid rgb(var(--border));
  }
  .tab {
    padding: 6px 14px;
    border: 0;
    border-bottom: 2px solid transparent;
    background: transparent;
    color: rgb(var(--fg-muted));
    font-size: 0.82rem;
    font-weight: 600;
    cursor: pointer;
  }
  .tab:hover {
    color: rgb(var(--fg));
  }
  .tab.active {
    color: rgb(var(--accent));
    border-bottom-color: rgb(var(--accent));
  }
  .svc {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 14px 15px;
    border: 1px solid rgb(var(--border));
    border-radius: 11px;
    background: rgb(var(--panel));
  }
  .previewWrap {
    display: flex;
    justify-content: center;
    padding: 12px;
    background: rgb(var(--bg));
    border: 1px solid rgb(var(--border));
    border-radius: var(--radius);
  }
  .previewPanel {
    /* Hug the content like the real widget does. */
    width: max-content;
    min-width: 150px;
    max-width: 100%;
    padding: 9px 11px;
    background: rgb(var(--panel));
    border: 1px solid rgb(var(--border));
    border-radius: 12px;
  }
  .previewPanel,
  .thumb {
    --widget-label-wrap: normal;
    overflow-wrap: anywhere;
  }
  .field {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .field.col {
    flex-direction: column;
    align-items: stretch;
  }
  .flabel {
    font-size: 0.8rem;
    font-weight: 600;
    color: rgb(var(--fg-muted));
    min-width: 96px;
  }
  .fval {
    font-size: 0.78rem;
    font-variant-numeric: tabular-nums;
    min-width: 40px;
    text-align: right;
  }
  input[type="range"] {
    flex: 1;
    accent-color: rgb(var(--accent));
  }
  .toggle {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .stepperVal {
    min-width: 22px;
    text-align: center;
    font-size: 0.82rem;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .tbtn {
    padding: 5px 12px;
    font-size: 0.78rem;
    font-weight: 600;
    border: 1px solid rgb(var(--border));
    border-radius: 8px;
    background: rgb(var(--panel));
    color: rgb(var(--fg-muted));
    cursor: pointer;
  }
  .tbtn.active {
    background: rgb(var(--accent));
    border-color: rgb(var(--accent));
    color: rgb(var(--on-accent));
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, max(220px, calc(220px * var(--widget-font-scale)))), 1fr));
    gap: 10px;
    margin-top: 4px;
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 10px;
    border: 1.5px solid rgb(var(--border));
    border-radius: 10px;
    background: rgb(var(--panel));
    cursor: pointer;
    text-align: left;
  }
  .card:hover {
    border-color: rgb(var(--accent) / 0.5);
  }
  .card.selected {
    border-color: rgb(var(--accent));
    box-shadow: 0 0 0 1px rgb(var(--accent));
  }
  .thumb {
    min-height: 60px;
    display: flex;
    align-items: center;
    pointer-events: none;
    container-type: inline-size;
  }
  .thumb > :global(*),
  .previewPanel :global(.pair.compact > .grp),
  .thumb :global(.pair.compact > .grp) {
    max-width: 100%;
  }
  .previewPanel :global(.pair.compact),
  .thumb :global(.pair.compact) {
    flex-wrap: wrap;
  }
  @container (max-width: 240px) {
    .thumb :global(.da:not(.compact)),
    .thumb :global(.hx:not(.compact)) {
      flex-direction: column;
      align-items: stretch;
    }
    .thumb :global(.arcwrap),
    .thumb :global(.hexwrap) {
      align-self: center;
    }
  }
  .cardlabel {
    font-size: 0.72rem;
    font-weight: 600;
    color: rgb(var(--fg-muted));
  }
  .check {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 0.82rem;
    cursor: pointer;
  }
  .check input {
    accent-color: rgb(var(--accent));
  }
  .layoutOptions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 16px;
    margin: 0;
    padding: 6px 0 0;
    border: 0;
  }
  .layoutOptions legend {
    padding: 0;
  }
  .orderRow {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 7px 4px;
    border-bottom: 1px solid rgb(var(--border));
    border-top: 2px solid transparent;
    border-bottom-width: 1px;
    cursor: grab;
  }
  .orderRow:last-child {
    border-bottom: none;
  }
  .orderRow.dragging {
    opacity: 0.4;
  }
  .orderRow.dropBefore {
    border-top-color: rgb(var(--accent));
  }
  .orderRow.dropAfter {
    border-bottom-color: rgb(var(--accent));
    border-bottom-width: 2px;
  }
  .grip {
    color: rgb(var(--fg-muted));
    font-size: 0.9rem;
    line-height: 1;
    flex-shrink: 0;
  }
  .orderIcon {
    display: inline-flex;
    flex-shrink: 0;
    color: rgb(var(--m1));
  }
  .orderName {
    font-size: 0.82rem;
  }
  .orderName.off {
    opacity: 0.45;
    text-decoration: line-through;
  }
  .orderShow {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 0.74rem;
    color: rgb(var(--fg-muted));
    cursor: pointer;
  }
  .orderActions {
    display: flex;
    gap: 4px;
    margin-inline-start: auto;
  }
  .orderActions .tbtn[aria-disabled="true"] {
    opacity: 0.45;
    cursor: default;
  }
  .hint {
    margin: 0;
    font-size: 0.76rem;
    color: rgb(var(--fg-muted));
  }
</style>

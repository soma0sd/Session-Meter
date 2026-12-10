// Typed wrappers over Tauri IPC. All payloads use snake_case to match Rust serde defaults.
// Outside Tauri (a plain browser preview) the getters return mock data so the UIs render
// for visual development; this branch never runs in the packaged app.
import { invoke } from "@tauri-apps/api/core";
import { matchLocale, type Language, type Locale } from "./i18n";

export interface WindowUsage {
  remaining: number;
  utilization: number;
  resets_at: string; // ISO-8601
}

export interface Bucket {
  key: string;
  label: string;
  remaining: number;
  utilization: number;
  resets_at: string;
}

export type UsageStatus = "ok" | "unauthorized" | "not_running" | "not_installed" | "not_logged_in" | "error";

export interface UsageSnapshot {
  service_id: string;
  /** Legacy field name for the provider's primary headline window. Not always a 5-hour window. */
  five_hour: WindowUsage | null;
  weekly_primary: WindowUsage | null;
  primary_key: string | null;
  secondary_key: string | null;
  buckets: Bucket[];
  organization_name: string;
  account_email: string;
  subscription: string;
  fetched_at: string;
  status: UsageStatus;
}

export interface HistoryPoint {
  at: string; // ISO-8601
  five_hour: number | null;
  weekly: number | null;
}

export interface NotifySettings {
  enabled: boolean;
  session_threshold: number;
  weekly_threshold: number;
  on_reset: boolean;
}

export interface WidgetConfig {
  style: string;
  display_mode: "remaining" | "used";
  opacity: number;
  ui_scale: number;
  always_on_top: boolean;
  move_lock: boolean;
  visible: boolean;
  /** Antigravity-only: which model-group bucket pair ("gemini" | "3p") the widget/tray
   *  headline shows. Ignored by every other service. */
  headline_group: "gemini" | "3p";
}

export const DOCK_LAYOUTS = ["grid", "stack-mini", "ring-row", "spark-line"] as const;
export type DockLayout = (typeof DOCK_LAYOUTS)[number];

/** Docked services share a window and move together. See the Widget Style window's Placement
 *  tab. The dock has its own opacity, font scale, always-on-top and move-lock settings, since the
 *  per-service ones only apply to a service's own window. */
export interface DockConfig {
  enabled: boolean;
  /** Older client defaults may omit these fields. The backend supplies defaults on load. */
  layout?: DockLayout;
  columns: number;
  /** Service ids in placement order. */
  order: string[];
  opacity: number;
  ui_scale: number;
  always_on_top: boolean;
  move_lock: boolean;
  anchor_x: number;
  anchor_y: number;
}

/** Everything `setDockConfig` can change - deliberately excludes the anchor (the docked
 *  window's position), which only the window being dragged may write. */
export type DockConfigPatch = Partial<Omit<DockConfig, "anchor_x" | "anchor_y">>;

export interface Settings {
  theme: "light" | "dark" | "system";
  language: Language;
  refresh_interval_min: number;
  github_auto_install_updates: boolean;
  /** Per-service widget config, keyed by service id. */
  widgets: Record<string, WidgetConfig>;
  notify: NotifySettings;
  history_retention_days: number;
  org_name: string;
  account_email: string;
  dock: DockConfig;
}

export type WidgetConfigPatch = Partial<Pick<WidgetConfig, "style" | "display_mode" | "opacity" | "ui_scale" | "always_on_top">>;
export type SettingsPatch = Partial<Pick<Settings, "theme" | "language" | "refresh_interval_min" | "github_auto_install_updates" | "notify">> & {
  widgets?: Record<string, WidgetConfigPatch>;
};

/** The defaults Rust applies to a service with no saved widget config (`WidgetConfig::default`). */
export function defaultWidgetConfig(): WidgetConfig {
  return {
    style: "focus-slim-detailed",
    display_mode: "remaining",
    opacity: 0.9,
    ui_scale: 1,
    always_on_top: true,
    move_lock: false,
    visible: true,
    headline_group: "gemini",
  };
}

/** WidgetConfig with defaults applied for a service missing from the map. */
export function widgetConfig(s: Settings, service: string): WidgetConfig {
  return s.widgets?.[service] ?? defaultWidgetConfig();
}

export interface SessionStatus {
  logged_in: boolean;
  org_name: string;
  email: string;
}

export interface ServiceStatus {
  id: string;
  name: string;
  logged_in: boolean;
  widget_available: boolean;
  org_name: string;
  email: string;
  /** Plan / subscription (e.g. "Claude Ultra", "Gemini Pro"). */
  subscription: string;
  /** Last snapshot status, or empty before the first query completes. */
  live_status: UsageStatus | "";
}

export interface UpdateInfo {
  available: boolean;
  version: string;
  notes: string;
}

const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

function call<T>(cmd: string, args: Record<string, unknown> | undefined, mock: () => T): Promise<T> {
  if (!inTauri) return Promise.resolve(mock());
  return invoke<T>(cmd, args);
}

// --- mock data (browser preview only) ---
function iso(offsetMs: number): string {
  return new Date(Date.now() + offsetMs).toISOString();
}
function mockUsage(service?: string): UsageSnapshot {
  const b = (key: string, label: string, remaining: number, resetMs: number): Bucket => ({
    key,
    label,
    remaining,
    utilization: 100 - remaining,
    resets_at: iso(resetMs),
  });
  if (service === "gemini") {
    const buckets = [
      b("gemini-3.1-pro-preview", "Gemini 3.1 Pro Preview", 100, 6 * 3600_000),
      b("gemini-3-flash-preview", "Gemini 3 Flash Preview", 74, 6 * 3600_000),
      b("gemini-3.1-flash-lite", "Gemini 3.1 Flash Lite", 92, 6 * 3600_000),
    ];
    return {
      service_id: "gemini",
      five_hour: { remaining: 100, utilization: 0, resets_at: buckets[0].resets_at },
      weekly_primary: { remaining: 74, utilization: 26, resets_at: buckets[1].resets_at },
      primary_key: "gemini-3.1-pro-preview",
      secondary_key: "gemini-3-flash-preview",
      buckets,
      organization_name: "you@example.com",
      account_email: "you@example.com",
      subscription: "Gemini Code Assist in Google One AI Pro",
      fetched_at: iso(0),
      status: "ok",
    };
  }
  if (service === "codex") {
    const buckets = [
      b("codex-5h", "Codex 5-hour", 61, 2 * 3600_000),
      b("codex-weekly", "Codex weekly", 43, 4 * 86_400_000),
    ];
    return {
      service_id: "codex",
      five_hour: { remaining: 61, utilization: 39, resets_at: buckets[0].resets_at },
      weekly_primary: { remaining: 43, utilization: 57, resets_at: buckets[1].resets_at },
      primary_key: "codex-5h",
      secondary_key: "codex-weekly",
      buckets,
      organization_name: "Codex",
      account_email: "",
      subscription: "ChatGPT Plus",
      fetched_at: iso(0),
      status: "ok",
    };
  }
  if (service === "antigravity_ide") {
    const buckets = [
      b("gemini-5h", "Gemini 5-hour", 85, 3 * 3600_000),
      b("gemini-weekly", "Gemini weekly", 98, 5 * 86_400_000),
      b("3p-5h", "Claude/GPT 5-hour", 100, 3 * 3600_000),
      b("3p-weekly", "Claude/GPT weekly", 67, 5 * 86_400_000),
    ];
    return {
      service_id: "antigravity_ide",
      five_hour: { remaining: 85, utilization: 15, resets_at: buckets[0].resets_at },
      weekly_primary: { remaining: 98, utilization: 2, resets_at: buckets[1].resets_at },
      primary_key: "gemini-5h",
      secondary_key: "gemini-weekly",
      buckets,
      organization_name: "",
      account_email: "",
      subscription: "",
      fetched_at: iso(0),
      status: "ok",
    };
  }
  if (service === "grok") {
    const bucket = b("grok-usage", "Grok usage", 25, 2 * 3600_000);
    return {
      service_id: "grok",
      five_hour: { remaining: bucket.remaining, utilization: bucket.utilization, resets_at: bucket.resets_at },
      weekly_primary: null,
      primary_key: bucket.key,
      secondary_key: null,
      buckets: [bucket],
      organization_name: "Grok",
      account_email: "",
      subscription: "SuperGrok",
      fetched_at: iso(0),
      status: "ok",
    };
  }
  const buckets = [
    b("five_hour", "5-hour session", 62, 2 * 3600_000),
    b("seven_day", "Weekly (7 days)", 88, 4 * 86_400_000),
    b("seven_day_opus", "Weekly (Opus)", 41, 4 * 86_400_000),
  ];
  return {
    service_id: "claude",
    five_hour: { remaining: 62, utilization: 38, resets_at: buckets[0].resets_at },
    weekly_primary: { remaining: 88, utilization: 12, resets_at: buckets[1].resets_at },
    primary_key: "five_hour",
    secondary_key: "seven_day",
    buckets,
    organization_name: "Preview Org",
    account_email: "you@example.com",
    subscription: "Claude Max",
    fetched_at: iso(0),
    status: "ok",
  };
}
function mockSettings(): Settings {
  // Browser preview only: `?style=<catalog id>&scale=1.3` overrides the widget appearance.
  const params = new URLSearchParams(location.search);
  const style = params.get("style") || "focus-slim-detailed";
  const scale = Number(params.get("scale")?.trim() || 1);
  const ui_scale = Number.isFinite(scale) ? Math.max(0.8, Math.min(1.5, scale)) : 1;
  const widget = (): WidgetConfig => ({ ...defaultWidgetConfig(), style, ui_scale });
  return {
    theme: "system",
    language: "auto",
    refresh_interval_min: 5,
    github_auto_install_updates: false,
    widgets: {
      claude: widget(),
      codex: widget(),
      gemini: widget(),
      antigravity_ide: widget(),
      grok: widget(),
    },
    notify: { enabled: true, session_threshold: 80, weekly_threshold: 80, on_reset: true },
    history_retention_days: 30,
    org_name: "Preview Org",
    account_email: "you@example.com",
    dock: {
      enabled: params.get("mode") === "dock",
      layout: DOCK_LAYOUTS.find((layout) => layout === params.get("layout")) ?? "grid",
      // Preview only: `?cols=N` overrides the column count.
      columns: Number(params.get("cols")) || 2,
      order: [],
      opacity: 0.9,
      ui_scale,
      always_on_top: true,
      move_lock: false,
      anchor_x: 0,
      anchor_y: 0,
    },
  };
}
function mockHistory(): HistoryPoint[] {
  const pts: HistoryPoint[] = [];
  for (let i = 48; i >= 0; i--) {
    const t = -i * 30 * 60_000;
    pts.push({
      at: iso(t),
      five_hour: Math.max(0, 100 - ((48 - i) % 20) * 5),
      weekly: Math.max(0, Math.round(100 - (48 - i) * 0.8)),
    });
  }
  return pts;
}

// --- usage (per service; omit the argument for the default Claude service) ---
export const getUsage = (service?: string) =>
  call<UsageSnapshot | null>("get_usage", { service }, () => mockUsage(service));
export const refreshNow = (service?: string) =>
  call<UsageSnapshot>("refresh_now", { service }, () => mockUsage(service));
export const getHistory = (range: string, service?: string) =>
  call<HistoryPoint[]>("get_history", { range, service }, mockHistory);

// --- settings ---
export const getSettings = () => call<Settings>("get_settings", undefined, mockSettings);
export const setSettings = (settings: SettingsPatch) =>
  call<void>("set_settings", { settings }, () => undefined);
export const getEffectiveLocale = () =>
  call<Locale>("get_effective_locale", undefined, () => matchLocale(navigator.language) ?? "en");

// --- session (per service; omit the argument for the default Claude service) ---
export const getSessionStatus = (service?: string) =>
  call<SessionStatus>("get_session_status", { service }, () => ({
    logged_in: true,
    org_name: "Preview Org",
    email: "you@example.com",
  }));
export const getServicesStatus = () =>
  call<ServiceStatus[]>("get_services_status", undefined, () => [
    { id: "claude", name: "Claude", logged_in: true, widget_available: true, org_name: "Preview Org", email: "you@example.com", subscription: "Claude Max", live_status: "ok" },
    { id: "codex", name: "Codex", logged_in: true, widget_available: true, org_name: "Codex", email: "", subscription: "ChatGPT Plus", live_status: "ok" },
    { id: "gemini", name: "Gemini", logged_in: true, widget_available: true, org_name: "Gemini", email: "you@example.com", subscription: "Gemini Pro", live_status: "ok" },
    { id: "antigravity_ide", name: "Antigravity", logged_in: true, widget_available: true, org_name: "", email: "", subscription: "", live_status: "ok" },
    { id: "grok", name: "Grok", logged_in: true, widget_available: true, org_name: "Grok", email: "", subscription: "SuperGrok", live_status: "ok" },
  ]);
export const signIn = (service: string) =>
  call<void>("sign_in", { service }, () => undefined);
export const clearSession = () =>
  call<void>("clear_session", { service: "gemini" }, () => undefined);

// --- windows / widget ---
export const openSettingsWindow = () =>
  call<void>("open_settings_window", undefined, () => undefined);
export const openStatsWindow = () => call<void>("open_stats_window", undefined, () => undefined);
export const openStyleWindow = () => call<void>("open_style_window", undefined, () => undefined);
export const fitTrayMenu = (height: number) =>
  call<void>("fit_tray_menu", { height }, () => undefined);
/** Open the widget menu by the window or at the native cursor position. */
export const openWidgetMenu = (atCursor = false) =>
  call<void>("open_widget_menu", { at_cursor: atCursor }, () => undefined);
export const toggleWidget =() => call<void>("toggle_widget", undefined, () => undefined);
export const setAlwaysOnTop = (service: string, on: boolean) =>
  call<void>("set_always_on_top", { service, on }, () => undefined);
export const setMoveLock = (service: string, locked: boolean) =>
  call<void>("set_move_lock", { service, locked }, () => undefined);
export const setWidgetOpacity = (service: string, alpha: number) =>
  call<void>("set_widget_opacity", { service, alpha }, () => undefined);
export const setWidgetVisible = (service: string, visible: boolean) =>
  call<void>("set_widget_visible", { service, visible }, () => undefined);

// --- widget docking ---
export const setDockConfig = (patch: DockConfigPatch) =>
  call<void>("set_dock_config", { patch }, () => undefined);
export const setDockAlwaysOnTop = (on: boolean) =>
  call<void>("set_dock_always_on_top", { on }, () => undefined);
export const setDockMoveLock = (locked: boolean) =>
  call<void>("set_dock_move_lock", { locked }, () => undefined);
/** The services the docked window shows right now, in placement order. In the browser preview
 *  (`widget.html?mode=dock`) this is a fixed sample so the grid can be looked at. */
export const getDockMembers = () =>
  call<string[]>("get_dock_members", undefined, () => ["claude", "codex", "gemini", "antigravity_ide", "grok"]);

// --- system ---
export const setAutostart = (enabled: boolean) =>
  call<void>("set_autostart", { enabled }, () => undefined);
export const getAutostart = () => call<boolean>("get_autostart", undefined, () => false);
export const isMicrosoftStoreBuild = () =>
  call<boolean>("is_microsoft_store_build", undefined, () => false);
export const setTheme = (theme: string) => call<void>("set_theme", { theme }, () => undefined);
export const quitApp = () => call<void>("quit_app", undefined, () => undefined);

// --- auto-update ---
export const checkForUpdate = () =>
  call<UpdateInfo>("check_for_update", undefined, () => ({
    available: false,
    version: "",
    notes: "",
  }));
export const installUpdate = () => call<void>("install_update", undefined, () => undefined);
export const getUpdateState = () =>
  call<UpdateInfo | null>("get_update_state", undefined, () => null);
export const openNewsWindow = () => call<void>("open_news_window", undefined, () => undefined);
export const getChangelog = (locale: string) =>
  call<string>("get_changelog", { locale }, () => "");

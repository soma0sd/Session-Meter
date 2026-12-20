# Changelog

All notable changes to this project are documented here. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), this project adheres to
[Semantic Versioning](https://semver.org/), and entries are grouped by minor version.

## [2.3.6] - 2026-12-20

### Fixed

- Fixed a Windows Terminal window flashing on screen roughly every 15 minutes. When 15 minutes had passed since its last update check, the Antigravity CLI (`agy`) started a background updater whose child process opened a new console window. The app now ends that updater right after a usage query. To let `agy` still update itself, it is left alone once every 24 hours, and a window may show once on that run.

## [2.3.5] - 2026-12-16

### Fixed

- Fixed a browser sign-in page opening repeatedly when Antigravity usage was queried without an internet connection. If the token server cannot be reached, the app now skips that query without running `agy`.
- When a query fails because `agy` started a browser sign-in, Antigravity queries now pause for 30 minutes, so an expired sign-in no longer keeps opening the page.

## [2.3.4] - 2026-12-12

### Fixed

- Fixed the Claude cell often showing "usage temporarily unavailable". The `/usage` query now has a 60-second limit, and a temporary query failure keeps the previous values for about 10 minutes (three refresh intervals if longer), unless a usage reset has passed.

## [2.3.3] - 2026-12-12

### Fixed

- Fixed Claude's remaining weekly quota across all models appearing stuck at 100% after the Claude CLI added a day counter (for example, `day 5 of 7`) to its `/usage` output.

## [2.3.2] - 2026-12-11

### Fixed

- Claude usage polls (`claude -p "/usage"`) no longer leave a Claude Code session file per poll, which Codex Desktop imported as a new chat each time; fixed with `--no-session-persistence`.

## [2.3.1] - 2026-12-10

### Security

- Updated `Cargo.lock` to resolve 15 dependency security advisories (`rustls-webpki`, `webpki-roots`, `serde_json`, `url`, and others).

## [2.3.0] - 2026-12-10

### Added

- Added usage tracking for Grok. Query usage and the reset time are read from the Grok CLI and shown in widgets and statistics. The reset time is estimated from the rolling quota window.

### Changed

- Claude, Codex, and Antigravity usage is now read from each service's CLI (`claude`, `codex`, `agy`). The web sign-in windows and cookie or session storage for these services were removed, so the installed CLI and a CLI sign-in are required. When a sign-in is needed, the "Open CLI sign-in" button runs each CLI's own login command. Gemini is unchanged.

## [2.2.1] - 2026-12-07

### Fixed

- Fixed "Continue with Google" in the Claude sign-in window, which failed to open the Google window.

## [2.2.0] - 2026-12-07

### Added

- Resize individual widgets and the docked window from 80% to 150%. Text, charts, buttons, menus, and notices scale together.
- Choose sparklines from the Placement tab or the docked widget's context menu. Each service shows its usage trend, current percentages, and reset times. Antigravity shows one entry per model group.

### Fixed

- Style cards now have consistent sizing and alignment. The gallery keeps two columns as widget size changes and shows the live widget shape just below the size slider.

## [2.1.0] - 2026-12-06

### Added

- Added automatic login session refresh about six hours after each service's last authentication attempt and after Windows resumes from sleep.

### Changed

- Docked bar rows, ring rows, compact cells, and Antigravity groups now use service icons in place of colored dots and service names. The accessible names are preserved.

### Fixed

- Fixed an issue where temporary failures (HTTP 403 or 5xx responses, Cloudflare challenges, or network errors) or a single authentication rejection could delete a login session. Sessions are invalidated only after two confirmed authentication rejections.
- Session files are now written atomically. The app keeps them if decryption fails at startup and saves cookies that the server updates.
- Fixed an issue where the Claude widget stayed visible after signing out of Claude while another service was still signed in. The signed-out Claude widget appears as a sign-in prompt only when no service is signed in.

## [2.0.0] - 2026-12-05

### Added

- Docked widgets can use a cards, bars, or rings layout. All three support reordering, showing or hiding each service, and a column count, and Antigravity appears as separate Gemini and Claude·GPT entries.
- The docked window no longer shows a header; open its menu with a right-click.
- Right-click a single widget or the docked window to open the widget menu near the cursor. On the docked window, right-click is the way into the menu.
- Added the "Tick Row" widget style (one line, two thin lines for the 5-hour and weekly windows) and "Spark Line" (compact and detailed, a trend line of the 5-hour or weekly usage).

### Changed

- Compact styles show the time until reset for the 5-hour and weekly windows separately. A service without a 5-hour window shows its weekly window only.
- Merged "Segment Battery" and "Icons Only, One Line" into "Battery Line". Saved choices switch automatically.
- Reduced text, bars, rings, and padding in every style to shrink the widget.

## [1.10.0] - 2026-12-04

### Added

- A compact widget style, "Icons Only, One Line". Each service is one line of icon plus segmented gauge, and the widget header is gone: its tools live in a kebab (⋮) menu. When every docked service uses it, columns fit their content, which cuts the widget area sharply for four services. A secondary value equal to the primary one is left out.
- The kebab menu opens in its own window beside the widget, so it no longer flickers when the widget sits at the bottom of the screen. Always on top and move lock can be toggled from it, and pressing the kebab again closes the menu.

## [1.9.0] - 2026-12-04

### Added

- Five compact widget styles: Inline Chip, Twin Bars, Ring Dot, Segment Battery, Number Only.

### Changed

- The Antigravity widget now shows the 5-hour and weekly usage of both model groups (Gemini, Claude/GPT) at once. The group switch and the headline group setting are gone.
- Focus & Slim (Compact) names its secondary window; Hex Rings and Dual Semi-Arc (Compact) show the usage % in the centre. Small text in the detailed styles is larger.

### Removed

- The Concentric Rings styles and Vertical Pillars (Detailed) are removed. Widgets using them switch to Hex Rings (same variant) or Vertical Pillars (Compact); any other style that no longer exists falls back to Focus & Slim.

## [1.8.1] - 2026-11-30

### Fixed

- Settings no longer opens when the app is launched more than once at startup. A second launch within two minutes of the first is ignored; Settings stays available from the tray menu and the widget.

## [1.8.0] - 2026-11-26

### Added

- Added Japanese, Simplified Chinese, German, and Spanish. Choose from six languages, including Korean and English, in Settings.
- Automatic language selection recognizes supported Windows display languages. Language changes apply to open windows and notifications.

## [1.7.1] - 2026-11-25

### Added

- The GitHub build can install signed updates automatically when enabled in Settings. The Store build receives updates through Microsoft Store.

### Fixed

- The GitHub updater saves widget positions before launching the installer.

## [1.7.0] - 2026-11-24

### Added

- Up and down buttons reorder docked widgets, including when using a keyboard.
- History charts show a quota-remaining scale. A pointer or keyboard can select a timestamp to display the recorded values.
- Settings distinguish an active Antigravity IDE connection from usage fetched through the CLI.

### Changed

- Statistics tabs start with cached usage and load history in the background. Widgets load service data in parallel and avoid resizing when their dimensions stay the same.

### Fixed

- Failed update checks show an error and a retry button.
- The tray menu stays in the work area of the clicked monitor. The widget overflow menu opens where space is available and scrolls when needed.
- Reopening Settings, Statistics, or Widget Style restores an off-screen window after a monitor change.

### Security

- Removed ZIP handling from the signed NSIS updater and applied security patches for Rustls and Vite.

## [1.6.0] - 2026-10-31

### Changed

- **Claude plan rename**: Anthropic renamed Max 5x to Max and Max 20x to Ultra on 2026-10-30. The plan
  shown in the accounts panel and the stats window now uses the new names, even when the plan id still
  carries the old multiplier (`claude_max_5x`, `claude_max_20x`).
- **Claude plans without a 5-hour limit**: Ultra no longer has a 5-hour limit, so the usage response may
  omit the 5-hour session window. In that case the weekly limit becomes the headline metric and the
  widget, tray, stats window and alerts show the weekly usage only. Plans that still have a 5-hour limit
  look the same as before.

## [1.5.0] - 2026-10-28

### Added

- **Antigravity CLI secondary source**: when the Antigravity app is not running, the installed `agy`
  CLI is queried with `agy -p "/usage"`. The app is still tried first; the CLI is used only when the app
  is unreachable. The CLI query makes no model call and consumes no quota; if it fails (not installed,
  signed out, timeout) the widget shows "Launch needed" as before. The CLI reports no account details,
  so email and plan are empty on this path.
- **Gemini 4 Argon weekly limit**: when the source reports an Argon weekly limit, it is shown in the stats
  window and judged by the weekly alert threshold, with Korean and English labels. The widget and tray
  headline stays on the Gemini group as before.

## [1.4.3] - 2026-10-19

### Changed

- **Shorter Antigravity not-running message**: the widget and stats window message is now "Launch needed" (Korean: "실행 필요").

## [1.4.2] - 2026-10-14

### Fixed

- **Widget movement across monitors**: individual and docked widgets no longer snap back at
  monitor boundaries during dragging. Placement uses the union of all monitor work areas,
  including fully visible positions spanning adjacent monitors.
- **Off-screen recovery**: invalid positions move to the nearest fully visible position,
  excluding monitor gaps and taskbar areas. Periodic checks also recover widgets after monitor
  disconnection or work-area changes. Windows too large to fit maximize their visible area.

## [1.4.1] - 2026-10-13

### Fixed

- **Settings icon**: the settings button in the widget toolbar and collapsed menu showed a sun-like
  glyph instead of a gear; it now uses a proper gear icon.

## [1.4.0] - 2026-10-05

### Fixed

- **Codex sign-in immediately returning to signed out**: validate Codex usage with the token
  already obtained by the authenticated browser instead of replaying the session cookie through
  a separate HTTP client that can receive a Cloudflare challenge. Tokens stay in memory; only
  the encrypted browser cookie is persisted.
- **Codex session refresh**: when session refresh requires browser verification, restore the
  saved cookie in a hidden, isolated WebView2 helper. Browser challenges and transport failures
  preserve the signed-in state; only confirmed authentication expiry signs the account out.

## [1.3.0] - 2026-09-21

### Changed

- **Docked widgets share one window**: widget grid docking no longer snaps several per-service
  windows together. The docked services are now laid out as cells of a single widget window, so
  the group moves as one window and its columns and rows line up on their own, with no separate
  size-matching step. The docked window is titled SessionMeter, each cell carries its service's
  name and icon, and the widget style, display mode, and Antigravity model-group switch still
  follow each service's own settings. A docking group saved by the previous version keeps its
  on-screen position.
- **Settings for the docked window**: the Placement tab of the Widget Style window now sets the
  docked window's opacity and "Always on top". On the tab of a service that is part of the docked
  window those two controls are disabled, with a note saying where they live. The docked window's
  "Always on top" and "Lock position" can also be toggled from the widget header.
- **Widgets with "Always on top" off appear in the taskbar**: a widget window (the docked one
  included) whose "Always on top" is off now behaves like an ordinary window, with a taskbar
  button and an Alt+Tab entry, so it is easy to bring back when other windows cover it. Turning
  "Always on top" back on removes it from the taskbar as before. This also fixes the saved
  "Always on top" setting not being applied to the Claude widget at startup.
- **Antigravity model-group switch in compact styles**: compact styles now show the switch as
  two icon buttons (the Gemini sparkle and the Claude spark) tucked right under the percentage
  readout, instead of a labelled row across the whole widget. Detailed styles keep the labelled
  row; the full group names are available as the buttons' tooltips.
- **On-screen correction respects the taskbar**: when a widget or the docked window is moved
  back inside the screen, the target is now the work area (the screen minus the taskbar), so a
  window that is not always on top no longer ends up with its bottom under the taskbar. The
  correction also runs right after a window grows to fit new content.

## [1.2.0] - 2026-09-15

### Added

- **Antigravity model-group switch**: the Antigravity widget now has a switch below its readout
  for moving between the Gemini and Claude/GPT model groups without opening the Widget Style
  window. The choice is remembered and stays in sync with the window's headline group setting.
  Since the switch says which group is on screen, the widget's readout no longer repeats the
  group name and simply reads "5-hour" and "Weekly". The stats window and notifications keep
  the full names, where both groups appear side by side.
- **Matching widget sizes**: with widget grid docking on, docked widgets are sized to match the
  largest one among them, so the grid lines up. Widgets no longer end up at different widths
  just because one service's labels are longer. Turning docking off returns each widget to the
  size its own content needs.

### Fixed

- **Antigravity 5-hour alert threshold**: the Claude/GPT model group's 5-hour usage was judged
  against the weekly threshold instead of the 5-hour session one. It now uses the session
  threshold, so alerts fire as intended when the two are set to different values.
- **Antigravity alert labels**: desktop notifications were the one place that still showed
  Antigravity's quota names untranslated.

## [1.1.0] - 2026-08-26

### Added

- **Codex 5-hour session**: ChatGPT reports the Codex 5-hour session limit again, so SessionMeter
  shows it alongside the weekly quota. The session window becomes the headline window and the
  weekly quota the secondary one, matching how Claude is displayed across the widget, stats,
  history, and notifications. Plans without a 5-hour session limit (ChatGPT Pro, for example)
  keep showing the weekly quota alone, as before.

### Changed

- **Codex history migration**: existing Codex history stored the weekly quota in the headline
  slot. Once a session window is seen, past points move to the secondary series automatically,
  so the weekly trend in the Stats window stays continuous.

## [1.0.3] - 2026-08-20

### Fixed

- **Compact widget more-menu (⋮)**: the popover was positioned against the window instead of the
  widget panel, so an upward menu was clipped down to its last "Settings" row and took the usage
  body with it. The menu now attaches just below the panel (above it when there is no room
  below), never covers the body, and the window widens to keep item labels from being cut off.
- **Codex widget grid docking**: a service signed into while the app was already running stayed
  outside the docked group until the next restart. The Codex widget is now placed and moved with
  the grid like the others, and appears in the Widget Style window's Placement list right away.

### Changed

- **Compact widget countdown**: shows `D:HH:MM` once more than 24 hours remain before a reset.
  On Codex, whose headline window is a weekly quota, an unreadable `163:53` now reads `6:19:53`.

## [1.0.2] - 2026-08-20

### Fixed

- **Codex sign-in completion**: verify the OAuth access token from `/api/auth/session`, then
  revalidate quota with `Authorization`, `ChatGPT-Account-ID`, and `OAI-Product-Sku: codex`.
  This replaces the cookie-only quota request that could leave a completed sign-in waiting for 290 seconds.
- **Codex login-window closure**: replace synchronous helper cookie access with an asynchronous
  WebView2 CookieManager callback and a 10-second deadline, so the window closes after sign-in.
- **Codex expiry and race handling**: treat explicitly token-less signed-out sessions as logged
  out, and prevent an older poll from deleting a newly saved session or overwriting its quota state.

## [1.0.1] - 2026-08-20

### Fixed

- **Codex sign-in freeze**: moved the ChatGPT login window, in-page usage confirmation, and cookie
  capture into a dedicated helper process. The parent revalidates the returned cookie before DPAPI
  storage, and a Cloudflare check or WebView2 stall cannot freeze the tray, settings, or widgets.
- **ChatGPT Client Hints**: restricted the WebView2 Client Hint disabling arguments used for Gemini
  login so they are not applied to Codex or ordinary app windows.

## [1.0.0] - 2026-08-20

### Added

- **Codex subscription quota**: sign in with a ChatGPT account to view the Codex weekly limit
  in the tray, widgets, statistics, and history. The 5-hour session, OpenAI API token usage,
  cost, and additional model-specific limits are excluded.

### Changed

- **Compact widget more-menu overlay**: the menu now opens as a popover over the usage body, so
  opening it does not shift the body or adjacent docked widgets.

## [0.5.1] - 2026-07-23

### Fixed

- **Simplified tray popup**: Cleaned up the tray icon hover popup to display only the application name and version.
- **Automatic widget screen-edge clamping**: Automatically detects when any part of a widget (standalone or docked) is outside display bounds and repositions it inside the screen.

## [0.5] - 2026-07-22

### Added

- **Widget grid docking**: a new "Placement" tab in the Widget style window lets you snap several
  widgets into a grid; dragging any docked widget moves the whole group together. Column count and
  placement order are configurable.
- **Antigravity IDE quota widget**: a third monitored service tracking Antigravity IDE's (local
  language_server API) coding quota. No sign-in required: it automatically detects the running
  IDE. Shows 5-hour/weekly usage for both the Gemini model group and the Claude/GPT model group,
  with a toggle for which one the widget headlines. Unofficial API, Windows-only.

## [0.4] - 2026-07-22

### Added

- **Multi-service monitoring**: alongside Claude, SessionMeter can now track **Antigravity
  (Gemini subscription)** usage. Sign-in happens in a dedicated window running in a separate
  process, so a problem loading the sign-in page can't affect the rest of the app. There is no
  official API, so this relies on screen scraping and is offered as experimental.
- **Widget style window**: pick, **per service**, from 10 styles: five graphic concepts
  (horizontal bars, concentric rings, dual semi-arc, vertical pillars, hex rings), each in a
  detailed or compact variant. Includes a live preview and a remaining/used display toggle.
- **Per-service widgets**: each signed-in service gets its own widget window, with the service
  name shown in the title bar.
- **Per-service statistics tabs**: the statistics window separates each signed-in service into
  its own tab.
- **Separate dev build**: running a development build uses a distinct identifier (`-dev`) so it
  runs alongside the installed release without conflicting.
- **Service icon in widget titles**: each widget title now shows a brand-coloured service icon so
  the service is identifiable at a glance.

### Changed

- Widget settings moved from the settings window into the new **Widget style** window; the old
  detailed/compact toggle is replaced by the 10-style picker.
- The settings account section is now a **per-service sign-in/out list**.
- The tray menu's widget show/hide row is removed; each service's widget is now shown or hidden
  individually from the **Widget style** window.
- The compact widget styles show the time remaining in a clock format (`H:MM` / `M:SS`).
- The app checks for updates on startup and **every 10 minutes** (previously startup only).
- Renamed the **Antigravity** service to **Gemini** (display name and internal id); existing
  session, settings, widget position, and history are migrated automatically.
- The settings account list now shows each service's **account and subscription plan** together;
  Gemini's Google account email is captured best-effort on sign-in.

### Fixed

- **Widget position no longer resets after an update**: each widget's position is saved right
  before the auto-update restart, so widgets return to where you left them.
- **The tray menu's Quit item was sometimes clipped off-screen**: the menu window now sizes to
  its content.
- **Stabilized update delivery**: releases are published as a tagged prerelease instead of a
  draft, preventing the update installer URL from detaching from the version tag and 404-ing.
- **Fixed the statistics window sometimes not showing other services' tabs**: the signed-in
  service list is re-read when the window gains focus, so a tab missed due to startup timing
  (e.g. Gemini) now appears.
- **Fixed settings (widget style, refresh interval) resetting after an update**: a pre-0.4
  settings file is now rewritten to the current format on first launch instead of being
  re-derived every launch, and the settings/widget-style windows re-read the latest settings on
  focus so a change in one window can't be reverted by a stale save in another.
- **Fixed the app reverting to an older version after an update followed by a reboot**: when the
  autostart (launch-at-startup) entry pointed at a path that no longer matched the real
  executable, a reboot relaunched the stale old binary. On startup, if autostart is enabled, the
  app now re-registers it against the current executable path, self-healing the stale entry.
- **Fixed the widget style resetting to default after an update**: saving settings replaced the
  whole per-service widget map; it now merges, keeping the stored widget config for any service
  the save omits, so a settings save that runs before the widget config has loaded can no longer
  wipe the user's widget styles.
- **Fixed the what's-new window showing only up to version 0.3**: the fallback used when the
  GitHub fetch fails was a hand-maintained copy that had gone stale; it now bundles the actual
  changelog at build time, so it always matches the installed version. Multi-line entries are no
  longer truncated at their first line.

## [0.3] - 2026-07-19

### Added

- **Compact widget layout**: current-session and weekly usage shown as two donut charts on one
  row. Switch between detailed and compact in settings (detailed by default).
- **Subscription plan** shown in the statistics window (e.g. Claude Max 20x).
- **Time axis** across the top of the history chart.
- **Per-window alert thresholds**: set the used-% alert threshold for the current session and
  the weekly window independently. Disabling notifications also disables the sub-options.
- **Widget visibility watchdog**: re-checks the widget each refresh cycle and recovers a widget
  that drifted off-screen.

### Fixed

- **Settings and session no longer reset on update**: settings are written atomically and the
  widget position lives in a separate file, so an exit during an auto-update can no longer
  corrupt or reset them. A corrupted settings file is backed up and recovered to defaults.
- **Widget no longer stays off-screen (invisible)**: the minimized sentinel position is never
  saved, and an off-screen saved position falls back to the default corner.
- **Start Menu shortcut now shows the app icon after install**: the installer refreshes the
  shell icon cache so the custom icon appears right away (including any stale cache left by
  the earlier product name).
- History chart now plots by real time and adds a **30-day view** (24h / 7d / 30d render at
  their true scale). Fixed the "NaN" remaining time in the reset schedule.

### Changed

- Settings sections are grouped into cards. Removed the unused "tray window" option.

## [0.2] - 2026-07-18

### Added

- **Auto-update**: checks for a new version on startup and offers a one-click update from the
  widget icon button and the tray context menu (download, install, relaunch).
- **What's-new window**: shows the changelog in Korean or English per the language setting,
  fetched from the GitHub repository (falls back to a bundled copy when offline or before the
  repo is published).
- Show the account name and email in the statistics window.

### Fixed

- Fixed the widget flickering or disappearing when a tray double-click opened the statistics
  window (now honors the system double-click time).
- Show the widget immediately on first run (even before sign-in).

## [0.1] - 2026-07-18

### Added

- **Tray icon**: remaining 5-hour session usage shown by color (green/yellow/red), theme-aware.
  Left-click toggles the widget, double-click opens stats, right-click shows the custom menu.
- **Desktop widget**: 5-hour and weekly usage with reset countdown, always-on-top and
  move-lock toggles, opacity, and stats/settings shortcuts.
- **Statistics window**: all usage buckets, history chart, depletion forecast, reset schedule.
- **Custom themed context menu** and desktop notifications (80% / 95% used, reset).
- **Dark/light/system themes**, Korean/English UI (OS-locale auto-detect), launch at startup,
  single instance.
- **claude.ai session-cookie usage source**. The session is stored encrypted with Windows DPAPI.

[2.3.3]: https://github.com/soma0sd/Session-Meter/releases/tag/v2.3.3
[0.4]: https://github.com/soma0sd/Session-Meter/releases
[0.3]: https://github.com/soma0sd/Session-Meter/releases
[0.2]: https://github.com/soma0sd/Session-Meter/releases
[0.1]: https://github.com/soma0sd/Session-Meter/releases

# Odysseus architecture

How the pieces fit and the contracts between them. [SPEC.md](SPEC.md) says what Odysseus does; this says how. When the two disagree, the spec wins and this file gets fixed.

## Processes and ownership

```
app/ui (Svelte webview) ──invoke / "hermes" events──▶ app/src-tauri (Rust shell) ──ACP over stdio──▶ hermes-acp ──▶ Hermes gateway daemon
```

| Piece | Owns |
|---|---|
| **UI** (`app/ui`) | The interaction state machine: what the bar shows, eye states, toasts, the Hermes status card, the permission prompt, Settings and History screens. Never touches the disk or the network. |
| **Shell** (`app/src-tauri`) | OS integration: windows and their geometry, global hotkeys, tray, context menu, `settings.json`, selection capture and paste-back, foreground app and window title, screenshots, updater, launch at login. Finds, starts and supervises `hermes-acp`, and translates between ACP and the UI's protocol. |
| **Hermes Agent** (installed separately) | Everything on the backend side ([ADR 0001](adr/0001-hermes-is-the-whole-backend.md)): model providers and keys, sessions (threads), tools and their approvals, memory, skills, scheduled jobs (cron), plugins and MCP, in the **Hermes home** `%APPDATA%\odysseus\hermes`. |

Odysseus builds nothing on the backend side. A feature Hermes lacks is not rebuilt in the shell.

## The Hermes bridge (`app/src-tauri/src/hermes/`)

- **Finding Hermes.** `hermes-acp.exe` on `PATH`, else `%LOCALAPPDATA%\hermes\bin\hermes-acp.exe` (where Nous's installer puts it). Not found: status `missing`, and the bar offers Nous's install instructions. Odysseus never bundles Python or Hermes.
- **Starting it.** `hermes-acp` runs with `HERMES_HOME` set to the Hermes home, no console window, and the user's home folder as its working folder. It is a viewer of the home's **gateway daemon**: on connect it starts that daemon itself (full mode, so Hermes's cron ticker runs) and the daemon ends itself once nothing uses it. Odysseus doesn't start the daemon to chat, and does not put `hermes-acp` in a job object, so the daemon can outlive it. Two Hermes commands do touch it: Settings and the thread watcher attach with `hermes gateway attach --json --start` (which starts it if needed), and after a Settings change the reload runs `hermes gateway restart --detach` so the change is read. Hermes refuses that restart while work runs, so it is tried 3 times, 10 s apart; if Hermes keeps refusing, the user is told and it is tried again at the next start of `hermes-acp`. A new Hermes home's first start builds Hermes's own Python environment there (about 3 minutes, about 400 MB); the status says `starting` with `firstRun` meanwhile. Later starts take seconds.
- **Supervising it.** If `hermes-acp` exits, the shell restarts it with backoff (1 s doubling to 60 s, reset after 5 minutes up) and reports each step as a `status` event; `restart` retries at once. On quit the shell closes its stdin and ends it.
- **Replies that outlive `hermes-acp`.** Turns run in the gateway daemon, and the thread watcher stays attached as a viewer, so the turn goes on when `hermes-acp` closes unexpectedly. The reply is set aside (`acp::Orphan`), not failed. The next link resumes the thread and takes it back: `reply_resumed {id, text}` reopens the reply in the bar, ACP's updates stream into it, and the watcher's turn-done or not-running ends it. If the gateway doesn't say it still runs within 30 s, it fails as before. A deliberate restart (Restart, credentials copied, a Settings reload) cancels what runs first (`Link::stop_for_restart`) and ends it as stopped. *Hermes limit:* Stop can't cancel a reply taken back this way, because ACP's `session/cancel` only cancels what that `hermes-acp` admitted itself.
- **Timeouts.** ACP calls wait at most 30 s, and 120 s for opening a thread (`session/new`, `resume`, `load`). `initialize` (a new home's first one takes minutes) and `session/prompt` have no limit. Settings changes run one at a time (`Gateway::write_lock`), so two-key writes and list toggles never interleave.
- **ACP.** JSON-RPC 2.0, one object per line, over the child's stdio, with a small client of the shell's own on tokio (the `agent-client-protocol` SDK's strict types fight Hermes's extension fields). Used: `initialize`, `session/new`, `session/resume`, `session/load`, `session/list`, `session/prompt`, `session/cancel` and `session/set_config_option` (`reasoning_effort`); from Hermes, `session/update` notifications and `session/request_permission` requests. The translation from ACP updates to UI events and transcript rows is pure code (`translate.rs`), tested with real Hermes output.
- **Threads.** One thread is one Hermes session. The current session id is kept in `thread.json` in the data folder; at start the shell resumes it (`session/resume`, whose replay becomes the transcript), else starts a new one. Clear starts a new session; History lists Hermes's sessions (`session/list`) and reads one with `session/load`; Restore resumes it.
- **Replies.** `agent_message_chunk` → `text_delta`, `agent_thought_chunk` → `thinking_delta`, `tool_call` / `tool_call_update` → `tool_start` / `tool_end`, `usage_update` → `context`, `session_info_update` → `title`, the `reasoning_effort` config option → `thinking_changed`. The prompt's answer ends the reply (`reply_end`; `stopReason: "cancelled"` = aborted). A failed turn arrives as Hermes's explanation in the text plus a JSON-RPC error, which becomes an `error` event.
- **Steer and cancel.** A message sent while a reply runs goes to Hermes as `/steer <text>`: Hermes feeds it into the running turn at its next step, so the reply keeps its id. Cancel is `session/cancel`; the running prompt then ends `cancelled`.
- **Permissions.** Hermes's approval gate (`approvals.mode` in its `config.yaml`) asks through `session/request_permission`. The bar shows Hermes's own options in order (allow once, for this session, always, deny…); Esc dismisses it, which Hermes treats as not allowed.
- **Computer use.** Hermes's own `computer_use` toolset (cua-driver over MCP) does the work; Odysseus only shows it. It is on by default: once per Hermes home, at start, Odysseus writes `platform_toolsets.acp: [hermes-acp, computer_use]` unless the user already set that list (marker `.odysseus-computer-use-default`), then reloads Hermes once nothing runs so a chat already open gets the tool; the Add-ons switch changes it after that. A `computer_use` tool call switches the eyes to their computer-use look. When a step's result text says `screenshot saved to <path>` and the path is inside `<Hermes home>\cache\images`, the shell sends a 320 px PNG copy on `tool_end` (`image`, `hermes/shot.rs`); JPEGs get none. ACP carries no image content, so this is the only way to the picture. From the first `computer_use` call until the reply ends (or Hermes stops), every Odysseus window is excluded from screen capture (`SetWindowDisplayAffinity` `WDA_EXCLUDEFROMCAPTURE`): it stays on the screen but is absent from Hermes's screenshots. Hermes has no hook for "about to capture"; cua-driver clicks and types in the background, so nothing needs moving. Approvals for computer actions are ordinary `session/request_permission` prompts; cancel is ordinary `session/cancel`.
- **Memory.** Hermes's memory tool reports its saves in the tool result; the shell turns a successful one into a one-line `notice` ("Remembered: …"). There is no undo: memory belongs to Hermes.
- **Actions.** Replace and show actions run in a Hermes session of their own (their ids are kept in `action-sessions.json` so History can tell them apart); agent actions are a normal prompt in the thread.
- **First launch.** When the Hermes home has no provider credentials and the user's own Hermes (`%LOCALAPPDATA%\hermes`) does, the bar offers to copy them: `config.yaml` without its `platforms:` section, `auth.json`, and `.env` without messaging-platform lines (env tokens would make the gateway connect those bots). Existing files are kept as `.bak`. Key values are never shown or logged.

## The admin bridge (Settings)

Settings > Model, Tasks and Add-ons show and change what Hermes keeps. Odysseus has no logic of its own here: it calls Hermes and shows what comes back (`hermes/admin.rs`, `manage.rs`, `rows.rs`). Every call runs with Odysseus' Hermes home, never the user's own.

- **Two doors.** The `hermes` command line (found beside `hermes-acp`; `config get/set`, `skills search/uninstall`, `auth add`, `gateway restart`), and the gateway's JSON-RPC over a WebSocket on this machine. `hermes gateway attach --json --start` prints the address and a single-use ticket (it starts the gateway if none runs); the ticket goes in the WebSocket's subprotocol list and is never logged or shown. One connection is kept and opened when first needed; it is attached again once when it has gone away (a gateway that sat idle ends itself after 10 minutes).
- **Gateway methods used.** `model.options`, `cron.manage`, `plugins.manage`, `skills.manage` (list, browse, install), `mcp.servers.list/add/remove`, `mcp.catalog`, `toolsets.list`. Config is read and written through the command line (the gateway's `config.get` knows only a few keys): the model (`model.provider`, `model.default`), memory (`memory.memory_enabled`, `memory.user_profile_enabled`), `approvals.mode`, and the lists that switch add-ons off (`skills.disabled`, `agent.disabled_toolsets`, `mcp_servers.<name>.enabled`). Searching the skills hub uses `hermes skills search --json`, as the gateway's search fails in the Hermes this was built against. Which skills came from the hub (so can be removed) is read from Hermes's own `skills/.hub/lock.json`.
- **Computer use.** On means `computer_use` is in `platform_toolsets.acp` (Hermes's `hermes-acp` toolset leaves it out; an unset key means `["hermes-acp"]`); `computer_use_set` adds or removes only that entry and reloads Hermes like any other change. The driver's state is `hermes computer-use status` (read by its exit code and text); `computer_use_install` runs `hermes computer-use install` and streams each line it prints as an `install_progress` event, one install at a time.
- **Sign in.** `sign_in` opens a console window running `hermes auth add <provider>`: Hermes asks for the key or opens its own browser sign-in there. Odysseus never sees, shows or logs a key.
- **Applying changes.** Tool lists and plugins are read when a session starts, so after a change (not a task pause or resume) the shell waits 1.5 s for more clicks, waits until no reply or action runs, stops `hermes-acp`, runs `hermes gateway restart --detach` (no `-y`; a refusal is ignored), starts `hermes-acp` again and resumes the saved thread. The status goes `starting` meanwhile. Each change also sends a `settings_changed` event so an open Settings window reads the page again. The model change also switches the current thread through `session/set_config_option` when Hermes lists the model there.
- **Thinking default and the model lists.** Settings > Model has a Thinking select: `agent.reasoning_effort` (unset reads as Hermes's own default, `medium`), written by `thinking_default_set` (`config set`, with `--force` if Hermes refuses the key). When idle and the level is one the thread offers, the current thread follows through `session/set_config_option`, so `thinking_changed` updates the level the thinking hotkey steps from; no reload is asked for, as a new thread reads the key as it opens. `models_refresh` is `hermes_settings` with `model.options {refresh: true}` on the long wait (it asks the providers); it changes nothing, so no `settings_changed`.
- **The chat's real model.** The ACP `model` config option's current value comes with every config-options list (new, load, resume, updates, after a model switch) as `model_changed {model}` (`provider:model`). The bar does not show it (the model and thinking level are set only in Settings > Model); `hermes_settings` / `models_refresh` answers carry it as `threadModel`, so Settings notes when this chat's model is not the default.
- **The thread watcher.** Hermes publishes `review.summary`, `session.info` and every turn's `message.complete` on the gateway's event stream for every viewer of a session, but `hermes-acp` forwards none of them to a viewer that didn't start the turn. `admin::watch_thread` attaches to the current thread as one more viewer on a gateway socket of its own (`session.resume` with `omit_messages`), the way Hermes's own command line does. It follows the thread (`Hermes.thread`, set from `thread_changed` and cleared while Hermes is not ready), filters events on the session id the resume answer returns (it differs from the asked one after a compression), keeps a thread it left attached for 60 s before `session.detach` (a review can finish after a switch), and reconnects after a lost socket (1 s, 5 s, then 30 s). The ticket is never logged. If Hermes does not know the thread's id, nothing is watched for it. What it reports (`admin::Watch`):
  - **Learned.** Each non-empty summary is the `learned {text}` event and shows as a toast, "Hermes learned: ...". Hermes words it `💾 <label>: <summary>` in its locale; the marker and label are taken off.
  - **Model.** The model the gateway runs the thread with (`session.info`'s `model` and `provider`). It wins over ACP's model option, which names the catalog's first model for a thread with no model of its own. *Hermes limit:* before such a thread's first turn after a gateway start, the gateway doesn't know its model either, so the bar shows none. When the gateway reports the current thread with no model of its own (a thread opened before any model was set), Odysseus switches it to Hermes's default model (`model.provider`/`model.default`) with ACP's model switch, which Hermes keeps; otherwise Hermes would run the provider's first catalog model, not the one Settings shows.
  - **Running / turn done.** Whether a turn runs (the resume answer's `running`) and when it ended (`message.complete`, its final text). This ends a reply that outlived `hermes-acp` (below).
- **Old settings.** Builds before the rewrite kept backend settings in `settings.json`. At the first start with Hermes found, memory off (recall and tidy both off) and "Ask before running" on (Hermes then asks every time) are written to Hermes once; then those keys (`provider`, `main`, `quick`, `contextLimit`, `compactionReserveTokens`, `askBeforeRunning`, `alwaysAllow`, `assistantStyle`, `voiceProfiles`, `voice`, `memory`, `search`) are dropped from the file. Models, keys, voice and search are not carried over.

## Shell ↔ UI contract

[`app/ui/src/lib/protocol.ts`](../app/ui/src/lib/protocol.ts) is the source of truth; `hermes/protocol.rs` mirrors it with round-trip tests.

- UI → shell: **Commands** through `invoke("hermes_send")` (fire-and-forget) or `invoke("hermes_call")` (resolves with its data): `prompt`, `cancel`, `clear`, `set_thinking`, `transcript`, `history_list`, `history_read`, `history_restore`, `history_delete` (runs `hermes sessions delete <id> --yes` with no agent needed; refused for the current thread and for an id starting with `-`), `run_action`, `credentials_offer`, `credentials_copy`, `restart`, and the Settings commands answered by the admin bridge without a running agent: `hermes_settings`, `models_refresh`, `model_set`, `thinking_default_set`, `sign_in`, `memory_set`, `approvals_set`, `tasks_list`, `task_set`, `addons_list`, `addon_set`, `addon_remove`, `addon_browse`, `addon_install`, `computer_use`, `computer_use_set`, `computer_use_install`.
- Shell → UI: **Events** on the `hermes` webview event, to every window. `hermes_status` returns the last `status` for a window that opens later.
- Permission answers: `invoke("hermes_answer", { requestId, optionId })`.
- Other commands (`settings_*`, `window_*`, `screenshot`, `now_line`, `hotkeys_*`, `open_external`, `hermes_home`, `hermes_open_home`, …) and the shell's `ui` event (hotkeys, menu, drag and drop) carry the OS side.

## Windows

- **Main window** (label `main`): transparent, undecorated, always on top, skipped in the taskbar, no shadow. One webview that morphs, so only one renderer stays alive (the memory budget is 150 MB and WebView2 already takes about 62 MB).
  - Everything grows out of the pill. The window is a fixed **stage**, as wide as the widened bar (scrolled back through the conversation) and as tall as the pill plus the tallest bubble plus a 38 px **strip** on the pill's far side (`inset`; the meter and thinking level float there while you type), with the pill in one corner, in from the edge by the strip: the right corners when the pill is on the right half of its monitor, the bottom ones when it is in the lower 40% (`window::layout_for`). The bar stretches from the pill along the top (or bottom) edge and the bubble hangs under (or over) it.
  - The UI reports the stage size and the shapes it draws (`window_shape`; `app/ui/src/main/stage.ts`). On Windows the window is always the stage and is clipped to those shapes with `SetWindowRgn`, so the transparent rest neither paints nor takes clicks. The region is rounded like the pill and the bubble, one pixel outside their curve, since WebView2 can leave stray pixels in the corners of a square one, and nothing is resized while a reply streams. Growth is reported at once; shrinking after the close animation. Elsewhere there is no clipping, so a bare pill keeps a pill-sized window. Moves and resizes go through one `SetWindowPos` so no frame shows the old size at the new place.
  - Sizes by `eyes.size` (logical px): small pill 92×56, bar 400, widened 640, bubble up to 360; medium 116×70, 480, 760, 420; large 140×84, 560, 880, 480. The widened width is at most half the monitor, so the stage stays on it. The table lives in `stage.ts` and `EyeSize::pill`.
  - `pill`: at the remembered position (default: right edge, a third of the way down the primary monitor). Doesn't take focus. Draggable; snaps to the nearest screen edge within 24 px on release; the pill's position is saved per monitor setup. Changing the size keeps a flush edge flush (otherwise the centre).
  - Dragging (`window_drag`, `window::start_drag`): on Windows the shell moves the window itself, once per composed frame (`DwmFlush`), keeping the pill's corner of the stage under the pointer until the button comes up. Then the pill glides onto the edge it snaps to (140 ms, skipped when Windows animations are off) and the position is saved. Windows' own move loop isn't used for the mouse: it treats the stage as a title bar being dragged, so it painted a caption, and on release it can pull the window back down when the stage's top is above the screen. Touch and pen, and other platforms, still use the OS move, and a `Moved` that comes from anywhere else is settled 250 ms after the last one. When a drop changes which way things grow, the shell only announces the new layout; the window moves when the UI reports its shapes for it, together with the clip.
  - Bringing (`hotkeys.bring`, `window::bring_here`): the pill glides to rest beside the pointer, 12 px off, below and to the right unless that leaves the work area of the pointer's monitor (`window::bring_target`). Windows only, since the shell moves the window itself: about 420 ms on an ease-out-back curve that overshoots about 7%, once per composed frame, through the same frame stepper as the drop glide; a jump when Windows animations are off. The glide drives the pill's anchor and derives the window from it with the layout the UI last drew, so when the anchor crosses into another layout the shell announces it and the UI's shape report moves the window to the new corner, as after a drag. This works the same with the bar or transcript open. Nothing happens while the eyes are hidden or tucked away for a fullscreen app, or when the pointer is within 40 px of the pill. Another press retargets the glide; a drag cancels it. At the end the position is saved like a drop, but without the edge snap, which would pull the pill away from the pointer.
  - The window keeps the caption style the windowing library gives undecorated windows, and DWM's frame is off, so Windows would paint an old-style title bar over the eyes on activation. A subclass (`platform::plain_frame`) keeps the non-client paints and the title bar's commands (minimise, maximise, size, system menu) from reaching it.
  - `bar` and `transcript`: take focus. Replies under the resting pill (actions, errors, permission asks) open the bubble without opening the bar.
- **Settings** (`settings`) and **History** (`history`): ordinary decorated windows, created on demand and destroyed on close.
- Pages are a multi-page Vite build: `index.html` (main), `settings.html`, `history.html`.

## Linux

The shell runs on X11, and on Wayland desktops through XWayland ([ADR 0003](adr/0003-linux-runs-on-x11.md)). `lib::run` calls `platform::force_x11_backend` (`gdk::set_allowed_backends("x11")`) before Tauri starts, which affects only GTK in this process: Hermes and the apps it opens keep the session's backend. `platform/linux.rs` does with X11 requests (x11rb, pure Rust) what `windows.rs` does with Win32. Plain queries share one connection; the clipboard, the fullscreen watch and the hotkey hints each have their own connection and a thread that sleeps waiting for events. Without an X display (Wayland with no XWayland) each part reports "unknown" and the app still runs.

- **The main window** is its X11 window (`window::handle` reads it through `raw-window-handle` and keeps it). It stays the whole stage, as on Windows: `set_window_region` sets the Shape extension's *input* region to the shapes, rounded corners as one-pixel rows, so the transparent rest takes no clicks; it already paints nothing. Dragging and bringing move it with `ConfigureWindow`; a move that also resizes goes through GTK, since the window isn't resizable and its size hints would make the window manager refuse a direct resize. Frames are paced at 16 ms; `animations_enabled` reads GNOME's `enable-animations`.
- **Foreground window, title, process:** `_NET_ACTIVE_WINDOW`, `_NET_WM_NAME` (or `WM_NAME`), and `_NET_WM_PID` (or the X Resource extension's client pid). The process name is the executable's file name from `/proc/<pid>/exe`, or `comm` for an interpreter (`python3`, `java`). `WM_CLASS` stands in for the window classes. `focus_window` sends `_NET_ACTIVE_WINDOW` as a pager would and waits until the window manager has done it.
- **Selection:** the PRIMARY selection, which holds what is selected right now, read without touching the clipboard, and taken only when its owner's process is the foreground window's (some apps keep PRIMARY after the selection is gone). Then the simulated copy, as on Windows, with XTest `Ctrl+C`. Terminal emulators (`platform::is_linux_terminal`) get `Ctrl+Shift+C` and `Ctrl+Shift+V` instead, since `Ctrl+C` interrupts the program running in them. The summon key never copies in terminals or editors with a terminal (VS Code and its forks by executable, JetBrains IDEs by their `jetbrains-*` window class). `clear_keys_for_input` releases the hotkey's modifiers through XTest, like `SendInput` on Windows.
- **Screenshots:** `GetImage` of the root window over the window's rectangle, widened by the window manager's frame (`_NET_FRAME_EXTENTS`) and narrowed by a GTK window's shadow (`_GTK_FRAME_EXTENTS`), clipped to the screen; 32-bit pixel formats only. A rootless XWayland (any Wayland desktop) has nothing on its root window, so there the window's own contents are read instead, without the title bar. A window marked `_NET_WM_STATE_HIDDEN` is minimized and gives an error.
- **Fullscreen:** a thread watches `_NET_ACTIVE_WINDOW` on the root window and `_NET_WM_STATE` on the active window. Fullscreen means `_NET_WM_STATE_FULLSCREEN`, not on a desktop-type window and not Odysseus' own.
- **Hotkey hints:** XInput 2 raw key events selected on the root window (`hint/xinput.rs`), mapped from keysyms to the same keys as Windows' Raw Input, and a timer thread. AltGr is `ISO_Level3_Shift` on X11, a key of its own, so `altgr_keys` reports no conflicts.
- **Packaging:** `tauri.linux.conf.json` builds a `.deb`, an `.rpm` and an AppImage on Ubuntu 22.04 (glibc 2.35). The updater installs each kind in place; the packages through `pkexec`. Launch at login writes an XDG autostart entry (for the AppImage, its own path).

## macOS

An unsigned preview, ad-hoc signed and not notarized; CI's `macos` job builds, bundles and starts it, and nobody has run it by hand. `platform/macos.rs` does with AppKit, Quartz and the Accessibility API (through the objc2 crates Tauri already builds, plus a few HIServices declarations of its own) what `windows.rs` does with Win32.

- **The main window** is placed through Tauri: `window::handle` is `None`, so there is no stage and no clipping. The window is transparent through `macOSPrivateApi` (Tauri's `macos-private-api` feature), on every Space (`set_visible_on_all_workspaces`), and the app runs as an accessory: no Dock icon or app menu (`ActivationPolicy::Accessory`, and `LSUIElement` in `Info.plist`).
- **Foreground window, title, process:** the window handle is a Quartz window id. `foreground_window` is the front app's (`NSWorkspace.frontmostApplication`) frontmost layer-0 window in the on-screen window list. The window list gives the owner's pid and the bounds; the title comes from it too with Screen Recording, else from the app's focused window through Accessibility. `input_window_classes` is the bundle id, plus `Chrome_Framework` when the app bundles a `<Name> Framework.framework` (Chrome, Edge, Electron, CEF), so accessibility queries stay away from Chromium as on Windows.
- **Selection:** the focused element's `AXSelectedText` through Accessibility, then the simulated copy: Cmd+C from a private event source, so held modifiers don't mix in. `summon_copy_allowed` is always true, since Cmd+C interrupts nothing. Keys are the ANSI positions of C and V. The first start shows macOS's Accessibility prompt (`request_accessibility`).
- **Screenshots:** `screencapture -x -o -l <window id>` into a temporary PNG; Quartz's window capture is gone from current SDKs. Needs Screen Recording.
- **Fullscreen:** no event exists, so a thread checks once a second whether the front app's frontmost window covers a whole display.
- **Hotkey hints:** a listen-only Quartz event tap (`hint/eventtap.rs`, Input Monitoring) on its own thread and run loop, mapping Mac key codes to the Windows virtual keys the hint state machine uses; Cmd is the Windows key. The hold timer is shared with X11 (`hint/deadline.rs`). macOS turns off a tap that is slow, and the callback turns it back on.
- **Packaging:** `tauri.macos.conf.json` bundles an `.app` and a `.dmg`, ad-hoc signed (`signingIdentity: "-"`), hardened runtime off, macOS 13 or newer. The release builds Apple Silicon and Intel on an Apple Silicon runner, one after the other, and the updater replaces the `.app` from its `.app.tar.gz`.

## Hotkeys

- Registered with `tauri-plugin-global-shortcut`.
- The summon key toggles the bar on a tap. (Hold to talk is gone until voice comes back through Hermes.)
- Bindings come from `settings.hotkeys`; an empty string means unbound. The leader key replaces `Ctrl+Alt` in every binding. Odysseus' default leader is `Ctrl+Alt+Shift`, so it can run beside Winku, which uses plain `Ctrl+Alt`. A leader made of modifiers is substituted directly. A leader that is an ordinary key (`F13`) is a held chord: the shell registers the leader, and the rest of each binding (`Space`, `1`, …) only while the leader is down.
- Failures are reported by the `hotkeys_status` command and event. Settings warns when a binding fails to register (taken by another app) and when the keyboard layout has AltGr (`Ctrl+Alt` types characters).

## `settings.json`

Owned by the shell (`app/src-tauri/src/settings.rs`); the TypeScript mirror is `app/ui/src/lib/settings.ts`. Unknown fields are kept; missing fields take defaults. Only the app's own settings live here: actions, keys and the leader key, eyes and appearance, updates, launch at login. Everything on the backend side is Hermes's `config.yaml` in the Hermes home.

## Data folder

`%APPDATA%\odysseus\` on Windows, `$XDG_DATA_HOME/odysseus` on Linux, `~/Library/Application Support/odysseus` on macOS.

```
settings.json           the app's settings
thread.json             the current thread's Hermes session id
action-sessions.json    Hermes session ids started for replace/show actions
hermes\                 the Hermes home (HERMES_HOME): config.yaml, .env, auth.json, sessions, skills, cron, Hermes's own environment
hermes-events.jsonl     with ODYSSEUS_DEBUG set: every command and event, for debugging
```

## Shipping

- **Updater:** `tauri-plugin-updater`, checking `https://github.com/racstan/Odysseus/releases/latest/download/latest.json`. Every update is verified against the public key in `tauri.conf.json`; CI signs releases with the private key in the `TAURI_SIGNING_PRIVATE_KEY` secret. `settings.updates`:
  - `auto` (default): check 30 s after start and every 6 hours, download in the background, then install when Odysseus quits (or on "Restart to update"). The eyes show a small dot from `update_ready` until then.
  - `notify`: check on the same schedule but don't download; the dot and "Restart to update" appear when one is available.
  - `off`: never check; Settings "Check now" still works.

  Debug builds never check on their own.

  Shell details (`src-tauri/src/update.rs`): the shell has no JS permissions for the updater; everything goes through `update_*`. Signatures are checked when the update is installed, not after the download. `update_ready` is sent once per change into `ready` (auto) or `available` (notify/off). Only the Quit menu item installs on the way out; any other exit (a crash, a system shutdown) leaves the downloaded update for the next check. Windows uses native TLS for update downloads; other platforms use rustls.
- **Launch at login:** `tauri-plugin-autostart` (the Run key on Windows), applied at startup and whenever `settings.launchAtLogin` changes. Release builds only.
- **Fullscreen apps:** the resting pill hides while a fullscreen app has focus (a game, a video, a presentation) and comes back when it loses focus. Windows watches foreground changes with a WinEvent hook rather than polling. The bar is never hidden this way. (`src-tauri/src/fullscreen.rs`.) The hook thread listens for `EVENT_SYSTEM_FOREGROUND`, and owns a hidden appbar window (`ABM_NEW`, never given any space) so Explorer's `ABN_FULLSCREENAPP` re-checks the foreground window when an app goes fullscreen after it takes focus (F11, a video). A location-change hook did this before and fired for every caret move and every pixel of a window drag. A window counts as fullscreen when its rect covers its monitor's rect and its class isn't `Progman`, `WorkerW`, `Shell_TrayWnd` or `Shell_SecondaryTrayWnd`. Odysseus' own windows never count. The pill shows again only if `eyes.hidden` is off. On Linux the window manager's `_NET_WM_STATE_FULLSCREEN` decides instead (see "Linux"), and on macOS a once-a-second check of the front window's bounds (see "macOS").
- **Releases:** there is no release workflow yet (Goal 1 removed Winku's). One will build the NSIS installer on Windows, then the `.deb`, `.rpm` and AppImage on Ubuntu 22.04, then the Apple Silicon and Intel `.dmg`s on macOS, sign the updater artifacts, and publish one GitHub Release with `latest.json` covering all of them. Builds are not code-signed (SPEC §1; the Mac apps are signed ad hoc, ADR 0005); the README explains SmartScreen and Gatekeeper.

## Module layout

```
app/src-tauri/src/
  lib.rs         builder, plugins, command registration
  hermes/        the Hermes bridge: mod.rs (state, commands, supervisor), protocol.rs (the contract),
                 install.rs (finding hermes-acp and hermes), home.rs (Hermes home, credentials copy),
                 rpc.rs (JSON-RPC over stdio), acp.rs (ACP calls), translate.rs (ACP to events, pure),
                 admin.rs (hermes command and gateway), manage.rs (Settings commands), rows.rs (answers to rows, pure)
  actions.rs     action hotkeys: selection, run_action, paste-back
  settings.rs    schema, defaults, load/save
  hotkeys.rs     registration, leader key, AltGr check
  hint.rs        hold-for-hints (Raw Input, XInput 2, event tap)
  window.rs      modes, the stage around the pill, shapes, snapping, saved positions
  menu.rs        context menu, tray (only while the eyes are hidden)
  commands.rs    #[tauri::command] functions
  capture.rs     now line, screenshots
  clipboard.rs   selection copy and paste-back helpers
  platform/      foreground app, selection, paste, screenshot (windows.rs, linux.rs on X11, macos.rs, fallback.rs)
  eyes_fx.rs, gaze.rs, fullscreen.rs, drop.rs, update.rs, eventlog.rs, devmode.rs

app/ui/src/
  main/          the main window: Eyes, Bar, Bubble, Transcript, Status card, permission prompt, toasts
  settings/      Settings window (Actions, Keys, Appearance, App, Hermes)
  history/       History window (Hermes sessions)
  lib/           protocol.ts, shell.ts (typed invoke/listen wrappers), mock.ts (browser preview), eyes/, shared components
```

## Testing and CI

Trying the app by hand: [TESTING.md](TESTING.md).

- Shell: `cargo test --lib` for pure logic (settings, hotkeys, snapping, the protocol mirror, ACP translation, the credentials filters). `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` stay clean.
- UI: `bun run check` (svelte-check) and `bun run test` (eye logic, stage geometry, hints, and the main state machine against a fake shell).
- By hand, with Hermes installed: a real conversation (streaming, a tool call with a permission prompt, steer, cancel, resume after a restart).
- Screenshots: `cd app && bun run ui:dev`, then `bun run screenshots`. Outside Tauri the UI runs on the browser mock (`app/ui/src/lib/mock.ts`), which drives the Hermes events; `?hermes=missing|starting|first|failed`, `?offer=1`, `?nothinking=1` and `?ask=1` show the other states.
- CI (GitHub Actions, `.github/workflows/ci.yml`): builds and tests the UI and the shell.

## Decisions not spelled out in the spec

- **One morphing main window** rather than separate pill and bar windows: one renderer instead of two keeps memory down. Settings and History are created on demand.
- **The UI drives interaction; the shell handles the OS.** The shell does the time-critical parts of a hotkey (grab the selection before focus moves) and then hands off to the UI through a `ui` event.
- **Hearts stay rare** with a 15-minute cooldown: hearts asked for again within it show as happy.
- **Lively eyes.** Always on: idle blinks and micro-emotions while the bar is hidden, pointer-follow and caret-glance, using only one-off timers in the UI and cheap Win32 calls in the shell. See SPEC §4.
- **Sleeping is still.** The spec's table gives sleeping a slow breathing loop, but the motion budget freezes all animation while the eyes are asleep. The budget wins, so sleeping shows still crescents.
- **Mood tags.** At each start the shell writes `hermes/mood.rs`'s hint into Hermes's `platform_hints.local.append` (only when it changed; a marker file `.odysseus-mood-hint` in the Hermes home remembers it), so the model begins each reply with `[mood:<name>]`. `SessionView` and action runs take the tag off each message as it streams (`MoodFilter`) and put the name on `reply_end`/`action_end` as `mood`. The UI checks it (`asMood`); with none it uses the fallback rules in `fallbackLook`: sorry after a failed tool or an apology, sympathy for a user who is down, then clear openings of the reply and clear words of the user, else happy (hearts if the user said thanks). The same write turns on Hermes's own act guard, `agent.intent_ack_continuation: true`: its default runs only for Codex-style models, and the companion's models otherwise end turns on "I'll check the monitors…" without the tool call; Hermes then re-prompts them to act (at most twice a turn). The hint also tells the model to act in the same reply rather than promise to.

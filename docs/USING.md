# Using Odysseus

Odysseus needs [Hermes Agent](https://hermes-agent.nousresearch.com/docs/getting-started/installation) installed: it is the part that answers. If it is missing, the bar says so and offers the install instructions. The first start sets up Hermes's own environment and takes about 3 minutes.

## Keys

The keys below start with `Ctrl+Alt`. Odysseus' default leader key is `Ctrl+Alt+Shift`, which replaces it, so out of the box the summon key is `Ctrl+Alt+Shift+Space`. Change the leader or any key in Settings > Keys.

| Keys | Does |
|---|---|
| `Ctrl+Alt+Space` | open or hide the bar. With text selected in another app, it brings that text to the bar instead, open or not |
| `Ctrl+Alt+1`-`5` | run an action on the selected text |
| `Ctrl+Alt+Q` | ask about the selected text |
| `Ctrl+Alt+S` | attach a screenshot of the current window |
| `Ctrl+Alt+X` | start a new thread |
| `Ctrl+Alt+T` | change how hard Hermes thinks (when it offers a choice) |
| `Ctrl+Alt+B` | bring Odysseus to the screen you're on |
| `Esc` | stop the reply; press again to hide the bar |
| `Ctrl+J` | show or hide the transcript, the whole thread |

Hold the leader key alone for a moment and small hints show what each key does. If `Ctrl+Alt` types characters on your keyboard layout (AltGr), Settings offers `Ctrl+Shift` instead.

## Drop files on Odysseus

Drag a file onto the eyes or the bar. The eyes go wide and the edge lights up while you hold it there. Let go and the bar opens: a picture is attached, like a screenshot, and any other file goes into the message as its path, so you can ask about it. Hermes reads files with its own tools, which start in your home folder.

## The eyes

The eyes follow your pointer around the screen while they are awake and not busy. Rub the pointer quickly back and forth over them and they giggle; keep at it and they show hearts. Asleep, a tickle wakes them with a start. With "reduce motion" on in your system, they stay still. [EYES.md](EYES.md) lists every look.

## The transcript

Odysseus keeps one thread going until you clear it. The bubble under the bar shows the latest reply; scroll up over it, or press `Ctrl+J`, to see the whole thread. Send a message while a reply is running and Hermes takes it in at its next step (a steer). `Esc` or the Stop chip cancels the reply.

## Permission prompts

When Hermes wants to run something risky, a prompt appears in the bubble with Hermes's own choices: allow once, for this thread, always, or deny. `Esc` counts as not allowed. How often Hermes asks is its `approvals.mode` setting in `config.yaml` in the Hermes home.

## Actions

Select text in any app and press `Ctrl+Alt+1`. The defaults are Rewrite, Fix grammar, Shorter (each replaces the selection, and `Ctrl+Z` in that app undoes it), Explain (shows in the bubble) and Do it (runs it as a task with Hermes's tools). You can edit all five in Settings > Actions.

You don't need an action key to work on a selection. Select text, open Odysseus with `Ctrl+Alt+Space`, and say what you want: "google this and check the facts". The selection shows in the bar as a pill; click its × to leave it out. In terminals, and in editors that have a built-in terminal (VS Code, JetBrains IDEs), use `Ctrl+Alt+Q` instead, because Odysseus won't press `Ctrl+C` there for you.

## History

Right-click the eyes > History lists your past threads and the actions you ran. They are Hermes sessions. Read one, search them, "Restore as current" to carry on a thread, or "Delete" to remove one for good (not the chat you are in: start a new chat first).

## Models, keys, memory and tools

All of that is Hermes's. Odysseus keeps its own **Hermes home** (`%APPDATA%\odysseus\hermes`, Settings > Hermes > Open folder), apart from any Hermes you use yourself. Its `config.yaml` holds the model and the rest of Hermes's settings. The first time Odysseus starts with an empty Hermes home, and you already use Hermes, the bar offers to copy your model and keys over. Hermes saves memory on its own; the transcript shows a one-line "Remembered: ..." when it does.

## Pick a model, sign in, add things

Right-click the eyes > Settings, then the **Hermes** group on the left.

- **Model.** Choose a provider and a model, then press "Use this model". A provider marked "Needs sign-in" has a Sign in button: it opens a window where Hermes asks for your key or opens its own sign-in in your browser. When Hermes says it is done, come back and press "Check again". Odysseus never shows your key. Memory turns Hermes's memory on or off. Permission prompts says when Hermes asks before it acts: every time, only when risky, or never.
- **Tasks.** The things Hermes does on a schedule, such as a reminder every morning. Ask for one in the bar ("remind me every weekday at 9 to stand up"). Here you can Pause, Resume or Remove it. Hermes runs tasks while Odysseus is running.
- **Add-ons.** Plugins, skills, MCP servers and toolsets. Each has a switch. Ones you installed have a Remove button. For skills and MCP servers, "Browse" opens Hermes's hub or catalog: search, page through and Install. For plugins, type a catalog name or `owner/repo` and press Install.

- **Computer use** (top of Add-ons, on by default). Lets Hermes look at your screen and click and type in your apps, in the background (it doesn't take your mouse). It needs Hermes's driver, cua-driver: if it is missing, press "Install cua-driver" and wait a few minutes. Then ask in the bar, for example "open Notepad and type hello". While Hermes works the eyes look focused, each step shows in the bubble with a small picture of what Hermes saw, and Hermes asks before it clicks or types (unless Permission prompts is "never"). Press Esc to stop it. Odysseus hides itself from Hermes's screenshots while it works.

Changes apply from the next reply: Odysseus waits until nothing is running, then restarts Hermes for a moment (the eyes show that Hermes is starting) and carries on with the same thread.

## What Hermes can't do yet

Odysseus shows what Hermes does and builds nothing Hermes lacks, so these wait for Hermes. Settings > Hermes has the same list.

- **Stop a reply picked up after a reconnect.** If Hermes's connection restarts while it answers, the reply carries on and shows again, but Stop is greyed (hover it to see why) until the reply ends.
- **List thinking levels with no chat open.** Settings > Model > Thinking then offers Odysseus's own copy of Hermes's levels, and says so.
- **Voice.** Talking and spoken replies come back in the next version, through Hermes's own speech (TTS).
- **Winku features Hermes has no part for:** Visuals (charts and pages drawn into a reply), memory undo, clipboard history and hold-to-talk are left out until Hermes offers them.

## The right-click menu

Right-click the eyes for Settings, History, Hide Odysseus and Quit. When an update is ready, it also shows Restart to update.

## Updates

Odysseus picks up your last chat when it opens. To start fresh every time instead, turn on "New chat each launch" in Settings > App; past chats stay in History.

Odysseus updates itself from GitHub Releases. It checks each update against Odysseus' signing key, then installs it when you quit or restart. You can switch this to "Tell me" or "Off" in Settings > App.

## Linux

Odysseus talks to the X server ([why](adr/0003-linux-runs-on-x11.md)). In an X11 session everything above works. In a Wayland session Odysseus runs through XWayland, which changes a few things:

- **Apps that run natively on Wayland are invisible to Odysseus.** Most GTK 4 and Qt 6 apps do, and so do Firefox and Chromium-based browsers when they're set to. With one of them in front, Odysseus doesn't know which app you're in, can't read your selection or paste a result back, and can't take a screenshot. Apps that run through XWayland (many Electron apps, older GTK 3 and Qt 5 apps, games) work normally. Choosing the X11 session at the login screen ("GNOME on Xorg", "Plasma (X11)") gives you everything.
- **Hotkeys on GNOME** only reach Odysseus while an XWayland app has focus. KDE Plasma passes them on when its setting for legacy X11 apps allows them to read keystrokes (System Settings, Application Permissions or Window Management, depending on the version).

A few things differ on Linux whatever the session:

- **The clipboard.** X11 has no clipboard store: the app that copied keeps the data. What Odysseus copies stays available while it runs, or longer if your desktop has a clipboard manager (most do).
- **Terminals** copy and paste with `Ctrl+Shift+C` and `Ctrl+Shift+V`, and Odysseus uses those in them. xterm and urxvt don't have those shortcuts, so rewriting a selection doesn't work there.
- **The tray icon** needs a status-notifier host. GNOME shows it only with the AppIndicator extension, which Ubuntu turns on by default.
- **Updates.** The AppImage updates itself like the Windows app. The `.deb` and `.rpm` ask for your password (through `pkexec`) to install an update.

## macOS

The Mac app is an unsigned preview ([why](adr/0005-macos-unsigned-build.md)): it hasn't been tried on a real Mac yet, so please [report](https://github.com/racstan/Odysseus/issues/new/choose) whatever doesn't work. macOS may ask you to allow an unsigned app the first time.

- **Keys.** Odysseus' `Alt` is Option and `Super` (or `Win`) is Cmd, so the summon key is `Ctrl+Option+Space` before the leader key changes it. macOS uses `Ctrl+Option+Space` to switch input sources when you have more than one; if it does on your Mac, pick another summon key in Settings > Keys.
- **Permissions.** macOS asks for each one the first time Odysseus needs it. You can turn them on or off later in System Settings > Privacy & Security:
  - **Accessibility** (asked at the first start): reading your selection and pasting a result back.
  - **Screen Recording**: screenshots of the window you're in, and window titles.
  - **Input Monitoring** (asked once Accessibility is on): the hotkey hints that appear while you hold a key's modifiers. They start as soon as it's allowed, no restart needed.

  Without one of them, that feature does less and the rest keeps working. Because the app isn't signed with a Developer ID, macOS treats each update as a new app, and the permissions stop working. So on a Mac, Odysseus tells you about an update instead of installing it on its own (Settings > App > Updates), and you choose when. If a feature stops working after an update, open its list in System Settings > Privacy & Security, remove Odysseus with the minus button and add it again, or run `tccutil reset All app.odysseus` in Terminal and let macOS ask again.
- **Copy and paste** use Cmd+C and Cmd+V, in terminals too (Cmd+C never interrupts a program on a Mac), so the summon key reads the selection there as well. It only copies when the app doesn't say what's selected, and never in code editors (VS Code and its forks, JetBrains IDEs, Sublime Text, Zed), where Cmd+C with nothing selected copies the whole line. They are sent as the keys where C and V sit on a US keyboard.
- **The clipboard.** When Odysseus puts your clipboard back after reading a selection or pasting, it marks it as transient, so clipboard managers don't record the copy twice. Content a password manager marks as concealed is never kept or read.
- **Fullscreen apps.** The resting eyes hide over a fullscreen app, as on Windows. The summon key still opens the bar on top of it, in the same Space.

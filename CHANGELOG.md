# Changelog

All notable changes to Odysseus are written down here.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and Odysseus uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Settings > App has "New chat each launch": when on, every launch starts a new chat instead of resuming the last one. Off by default.
- The face shows all its emotions during chats. Odysseus asks Hermes's model, through Hermes's own `platform_hints.acp.append` setting, to begin each reply with a hidden mood tag such as `[mood:proud]`. The tag never shows, not even while the reply streams, and the face takes on that mood. A reply without a tag is read more closely than before: an opening like "Done", "Unfortunately" or "Wow", or a user saying "haha" or "good night", now gives a matching look.
- Settings > Appearance: the preview offers every emotion, not just eight.
- Slash commands in the bar: typing `/` lists Odysseus's own commands (`/clear`, `/stop`, `/history`, `/settings`, `/thinking`, `/screenshot`, `/hide`, `/help` and more) with Hermes's commands, skills and plugin commands from its gateway's `commands.catalog`. Tab completes, Enter runs, Esc closes; `/skill` mid-message inserts a skill.
- Reading back through the chat from the idle bar: with the message box empty, Up or PageUp, or the wheel turned up over the bar, opens the transcript without sending anything; the same keys and the wheel scroll it, and stepping down past the newest message closes it.
- A **Continue** link under a reply that stopped on a step it never took ("…then closing the background one."), for the wordings Hermes's act guard doesn't catch. One click sends "Continue".
- History: "Delete" removes a past chat for good, through Hermes's `hermes sessions delete`, after asking "Delete for good?". The chat you are in can't be deleted.

### Changed

- Computer use is on by default, so Hermes can click and type without first finding the switch in Settings > Add-ons. Turning it off there stays off.
- While a reply waits on Hermes (nothing written yet, or a tool running), a faint note says "Talking to Hermes takes a few moments. Please wait." so the bar doesn't look stuck.
- The right-click menu's "Hide eyes" is now "Hide Odysseus", and it folds the open bar too.
- The input bar no longer shows the model and thinking-level chips; both are set in Settings > Model. The thinking-level hotkey still works and says the new level in a toast.
- The + (New chat) button reads "Please wait…" and is disabled while Hermes opens the new chat, then goes back to normal.
- The default look is the plain classic pill again. Settings on the Odysseus head, eyes only or full body, or on the untouched Greek look, move back to it once; the Greek look stays a choice in Settings > Appearance.
- Renamed the product from Achilles to Odysseus: repository racstan/Odysseus, app identifier `com.racstan.odysseus`, data folder `%APPDATA%\odysseus` and Hermes home `%APPDATA%\odysseus\hermes`.

### Fixed

- The transcript and History no longer show mood tags such as `[mood:happy]` on earlier replies of a chat Hermes replays.

- Long tasks no longer stop halfway on a promise ("I'll check the monitors…") with nothing done. Odysseus turns on Hermes's own guard for that in its Hermes home (`agent.intent_ack_continuation: true`), which re-prompts the model to act, and its hint asks the model to act in the same reply.

- The face never showed the model's mood: the mood instruction was kept under Hermes's `acp` platform, but chats run on its `local` platform, so the model never saw it. It now goes under `local` (new chats get it). When you're cross with Odysseus ("I'm angry at you"), the face looks sorry instead of smiling.
- A mood tag the model writes without `mood:` (like `[sympathetic]`) no longer shows at the start of the reply; the face takes the mood from it.
- After you approve a file edit, the reply no longer shows an extra row named "tool". Odysseus now skips the status updates of every kind of Hermes prompt.
- History keeps the open conversation up to date: it no longer offers "Restore as current" for the chat that already is current, and the preview shows new messages once a reply ends.

- Settings > Model: when the current chat runs a different model from the one new chats use, a "Use <model> in this chat" button moves it over.

- A chat opened before any model was set no longer runs the provider's first model (kimi-k3 on OpenCode Go) instead of the one Settings shows: Odysseus switches it to Hermes's default model when it opens.

- The bar shows the model Hermes really runs for a chat with no model of its own. It used to name the first model in Hermes's catalog. When Hermes doesn't know the model yet, the bar shows none.
- "Hermes learned" notices that arrive just after a chat switch are no longer lost, and the label is taken off in every language.
- A reply goes on when Hermes's connection restarts while it answers. It used to say "Hermes stopped while answering".
- If Hermes refuses to restart its gateway after a Settings change, Odysseus tries again and tells you. Settings changes no longer interleave, and Hermes calls that hang now time out.
- The thinking chip shows only a level Hermes confirmed. Settings offers Hermes's own thinking levels. Copying credentials finds your Hermes home through `HERMES_HOME`. A Settings error no longer shows Odysseus' windows in Hermes's screenshots.

### Added

- The bar has New chat and History buttons (New chat names its hotkey in the tooltip).
- Settings > Model: a Thinking level for new threads (the current thread follows when it can), a Refresh button for the model lists, and a note when this chat uses a different model than the default. The bar shows the chat's model as a quiet chip.
- "Hermes learned: ..." toast when Hermes's background review saves a memory or a skill, read from Hermes's own review summary.
- Computer use through Hermes: Settings > Add-ons has a Computer use switch and installs Hermes's cua-driver with its progress shown. While Hermes uses the computer the eyes have their own look, each step shows in the bubble with a small screenshot, approvals and Esc work as usual, and Odysseus' windows are left out of Hermes's screenshots.
- Settings > Model: pick Hermes's provider and model, sign in to a provider through Hermes's own sign-in (Odysseus never shows a key), turn memory on or off, and choose when Hermes asks before it acts. Settings > Tasks: pause, resume or remove Hermes's scheduled tasks. Settings > Add-ons: turn plugins, skills, MCP servers and toolsets on or off, install plugins, browse the skills hub and the MCP catalog, and remove what you installed. All of it goes through Hermes; Hermes is reloaded when nothing is running.
- Backend settings left in `settings.json` by earlier builds (memory off, "Ask before running") move to Hermes once, then are dropped from the file.
- Replies from Hermes Agent over ACP, with the reasoning, tool steps and context meter, and a Hermes status card in the bar (not installed, starting, stopped and retrying).
- Permission prompts from Hermes, answered in the bubble.
- Steer: a message sent during a reply goes to Hermes at its next step. Cancel stops a reply.
- Threads as Hermes sessions, resumed after a restart, and History listing Hermes sessions with search and "Restore as current".
- First-launch credentials copy: offers to copy the model and keys from the user's own Hermes into Odysseus' Hermes home, never showing or logging them.
- The default leader key is now `Ctrl+Alt+Shift`, so Odysseus can run beside Winku.
- The Odysseus repository: the desktop app (Svelte UI and Tauri shell) with Hermes Agent chosen as the whole backend ([ADR 0001](docs/adr/0001-hermes-is-the-whole-backend.md)).
- Windows build in GitHub Actions.

### Fixed

- Settings (Actions and Keys) and the thinking chip's tooltip show the keys as they really work, with the leader key in place of Ctrl+Alt (`Ctrl+Alt+Shift+1`, not `Ctrl+Alt+1`). Pressing the leader with a key in Settings keeps the leader applied.
- Changing the thinking level while Hermes is busy with a reply now says why it didn't change, instead of failing silently and marking the reply as failed.

- The context meter no longer shows the last thread's value after another thread is opened.
- A resumed thread whose first page has no title now takes its title from Hermes's session list.
- The About text names the licence: PolyForm Noncommercial 1.0.0.

### Removed

- Clipboard history, which nothing used (the marks that keep Odysseus' own clipboard writes private stay).
- Until Hermes offers them (voice comes back through Hermes's speech support): visuals, Odysseus' own memory, the profile and skills screens and memory undo, provider extensions and the model and provider settings, voice (talk and speech), web search keys, Winku's scheduler (Hermes's cron does tasks), computer use, and "Ask before running" with Always allowed (Hermes's `approvals.mode` takes their place).

# Your data

There is no account and no telemetry. Odysseus sends nothing itself: it only talks to Hermes Agent, which runs on your computer. Hermes talks to the model provider you set up in its own `config.yaml`, and to whatever its tools and add-ons reach. What Hermes sends, and where, is Hermes's doing; see its documentation.

- **Where it lives.** Odysseus' own files (settings, the id of the current thread) are in `%APPDATA%\odysseus` on Windows, `~/.local/share/odysseus` on Linux and `~/Library/Application Support/odysseus` on macOS. Everything Hermes keeps (conversations, memory, skills, scheduled tasks, model keys) is in the Hermes home, the `hermes` folder inside it. It is separate from any Hermes you use yourself.
- **Model keys** are Hermes's: `config.yaml`, `.env` and `auth.json` in the Hermes home. Odysseus never reads or shows their values.
- **The credentials copy.** On first launch, if the Hermes home has no model credentials and your own Hermes does, Odysseus offers to copy them into its own Hermes home: `config.yaml` without its messaging-platform section, `auth.json`, and `.env` without messaging-platform lines. Existing files are kept as `.bak`. Key values are never shown or logged.
- **What Hermes sees.** Each message you send carries a short note: the app and window title you're in, the text you have selected, and the kind and size of what's on the clipboard (not its contents). A screenshot goes only when you attach it.
- **The event log** (`hermes-events.jsonl`) exists only when you start Odysseus with `ODYSSEUS_DEBUG` set. It holds what you typed and what Hermes said, so don't share it blindly.
- **Clipboard.** To read a selection or paste a result back, Odysseus briefly uses the clipboard and puts your old contents back. On Linux it adds KDE's password-manager mark, and on macOS the transient mark, so clipboard managers that honour them don't record the copy twice. Content a password manager marks as private is never read.
- **Updates** are downloaded from GitHub Releases, checked against Odysseus' signing key. Nothing about you is sent.

Found a security problem? Please report it privately, as [SECURITY.md](../SECURITY.md) explains.

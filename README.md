# Odysseus

A desktop assistant that lives as a pair of eyes at the edge of your screen, powered by [Hermes Agent](https://github.com/NousResearch/hermes-agent).

Press a key to open a bar and type. Odysseus sends what you say to Hermes Agent and shows the reply in a bubble under the eyes. Everything behind the eyes (models, tools, memory, skills, add-ons, settings) is Hermes Agent's own; Odysseus is the desktop face on top of it. Select text in any app and a hotkey can rewrite it in place.

> [!NOTE]
> **Status: early.** Odysseus now answers through Hermes Agent over ACP: replies, permission prompts, steer, cancel, threads and History all come from Hermes. Voice is not back yet; it returns through Hermes's speech support. There are no releases yet, so for now you build it from source.

## What you need

- Windows 10 or 11 (Windows is the first platform; Linux and macOS code is inherited but untested).
- [Hermes Agent](https://hermes-agent.nousresearch.com/docs/getting-started/installation) installed. If it is missing, Odysseus says so and shows the install link. Odysseus keeps its own **Hermes home** (`%APPDATA%\odysseus\hermes`), apart from any Hermes setup you already use, and offers to copy your model and keys from yours the first time.

For how to use it, see [docs/USING.md](docs/USING.md).

## What Hermes can't do yet

Odysseus shows what Hermes does and builds nothing Hermes lacks, so these wait for Hermes. Settings > Hermes and [docs/USING.md](docs/USING.md#what-hermes-cant-do-yet) have the same list.

- **Stop a reply picked up after a reconnect.** If Hermes's connection restarts while it answers, the reply carries on and shows again, but Stop is greyed (hover it to see why) until the reply ends.
- **Name a new chat's model before it answers.** The bar says "Model shown after the first reply" until then.
- **List thinking levels with no chat open.** Settings > Model > Thinking then offers Odysseus's own copy of Hermes's levels, and says so.
- **Voice.** Talking and spoken replies come back in the next version, through Hermes's own speech (TTS).
- **Winku features Hermes has no part for:** Visuals (charts and pages drawn into a reply), memory undo, clipboard history and hold-to-talk are left out until Hermes offers them.

## Build from source

See [CONTRIBUTING.md](CONTRIBUTING.md#build-from-source).

## How it is put together

- `app/ui`: the Svelte UI (eyes, bar, bubble, transcript, settings, History).
- `app/src-tauri`: the Tauri/Rust shell (windows, hotkeys, tray, screen and clipboard access).
- Hermes Agent is the whole backend. Odysseus adds nothing of its own on the backend side; see [ADR 0001](docs/adr/0001-hermes-is-the-whole-backend.md).

[GLOSSARY.md](GLOSSARY.md) has the words the docs and code use.

## Contributing

Bug reports and ideas are welcome in [Issues](https://github.com/racstan/Odysseus/issues/new/choose). For a pull request, open an issue first so we can agree on the change. [CONTRIBUTING.md](CONTRIBUTING.md) covers building and the tests. Security problems go through [SECURITY.md](SECURITY.md).

## License

[PolyForm Noncommercial 1.0.0](LICENSE): free for any noncommercial use.

Odysseus started from the desktop app of [Winku](https://github.com/RyderAsKing/Winku). That code was released under the MIT License, whose notice it keeps:

<details>
<summary>MIT License (code that came from Winku)</summary>

```
MIT License

Copyright (c) 2026 Rajat Asthana

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

</details>

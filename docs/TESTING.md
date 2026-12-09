# Trying Odysseus by hand

The automated checks are in [ARCHITECTURE.md](ARCHITECTURE.md#testing-and-ci). This page is for looking at the app: in a browser on mock data, and in the real app with a real Hermes.

On-screen tests (any window you open) go on the smaller monitor, `\\.\DISPLAY2`, never the main screen. Headless Playwright is fine and preferred.

## In a browser: the mock

```powershell
cd app
bun run ui:dev
```

Open `http://127.0.0.1:5173/`. Outside Tauri the UI runs on `ui/src/lib/mock.ts`, which stands in for the shell and for Hermes: canned replies, transcript and History. Its header lists every URL parameter. Normal mock replies send a little reasoning first.

These switches show the states a real Hermes only reaches now and then:

| URL | What shows |
| --- | --- |
| `?hermes=missing` | Hermes is not installed: the status card with the install link |
| `?hermes=starting` | Hermes is starting |
| `?hermes=first` | Hermes is starting for the first time (setting up its environment, about 3 minutes) |
| `?hermes=failed` | Hermes stopped and is retrying, with a Try again button |
| `?offer=1` | Hermes is ready and offers to copy the model and keys from the user's own Hermes (the credentials copy) |
| `?nothinking=1` | Hermes reports no reasoning effort: the thinking-level button stays hidden |
| `?ask=1` | a prompt containing "clean up" shows a Hermes permission prompt |

Others in the mock's header: `?ctx=0.62` (context fullness), `?theme=snow`, `?eye=pink`, `?long=1`, `?many=1`, `?empty=1`, `?noroom=1`, `?altgr=1`, `?taken=action2`.

`?demo=` opens the bar and sends a prompt by itself, then plays a scripted reply with real timing. Add `&noauto` to wait for your own first send.

| URL | What plays |
| --- | --- |
| `?demo=thinking` | about 7 s of reasoning, then a short answer |
| `?demo=tools` | reasoning, then three tool steps (one fails) with reasoning between them, then the answer |
| `?demo=reply` | a short think, then a long streamed markdown answer |
| `?demo=long` | about 30 s of reasoning (for the eyes), then the answer |

The reasoning shows faintly under "Thinking" (three lines, newest in view), folds to one line once the answer or a tool step starts, and opens in full when that line is clicked.

### Screenshots and videos of the demos

With `bun run ui:dev` running (it must be this checkout's server: if port 5173 is taken, start another with `bunx vite --port 5199` and pass that port):

```powershell
cd app
$env:BASE_URL = "http://127.0.0.1:5173"; bun run demo-shots            # all four
$env:BASE_URL = "http://127.0.0.1:5173"; bun run demo-shots thinking tools   # some
```

Output in `app/.screenshots/demo/`: `<demo>-1-thinking-open.png`, `-4-folded.png`, `-5-expanded.png`, `-6-done.png` (the tools demo adds `-2-tool-running` and `-3-tool-failed`, long adds `-2-thinking-late`) and `<demo>.webm`, a recording of the whole run. The `long` demo takes about a minute.

`bun run motion-check` checks the motion budget (nothing runs at idle, reduced motion is still). `bun run screenshots` takes the general set.

## The real app with a real Hermes

This needs [Hermes Agent](https://hermes-agent.nousresearch.com/docs/getting-started/installation) installed.

```powershell
cd app
bun run dev
```

`bun run dev` is a dev build, so WebView2 devtools are available (right-click, Inspect). To keep your own settings and Hermes home untouched, point it at another data folder first: `$env:ODYSSEUS_DATA_DIR = "$env:TEMP\odysseus-try"`. The Hermes home is then `hermes` inside it. A new Hermes home's first start takes about 3 minutes and downloads about 400 MB; a copy of your own Hermes model and keys can be offered on the first launch (the credentials copy).

The hand test, in order:

1. Start the app. The bar shows the Hermes status until Hermes is ready.
2. Open the bar, send a message, and watch it stream: reasoning, text and the context meter.
3. Ask for something that runs a tool and needs approval (set `approvals.mode` in the Hermes home's `config.yaml` to ask). The permission prompt appears; answer it. Try `Esc` as well.
4. While a reply runs, send another message (steer), then cancel a reply with `Esc`.
5. Select text in another app and run an action: a replace action pastes the result back, a show action opens the bubble.
6. Clear the thread (`Ctrl+Alt+Shift+X` with the default leader), then open History and restore the old thread.
7. Quit and start again: the thread is resumed.

Shell-side tests that talk to a real Hermes are ignored by default. Run one on a scratch Hermes home with credentials, never one you care about:

```powershell
cd app/src-tauri
$env:ODYSSEUS_TEST_HERMES_HOME = "<scratch home>"; cargo test --lib live_ -- --ignored --nocapture
```

## The event log

`ODYSSEUS_DEBUG=1` makes the shell append what passes through the Hermes bridge to `hermes-events.jsonl` in the data dir, one JSON line each. `dir` is `in` for an event the bridge sends to the UI and `out` for a command it receives; `acp_in` and `acp_out` are the raw ACP messages to and from `hermes-acp`, and `stderr` is its error output:

```json
{"at":"2026-12-07T15:04:05.123+01:00","dir":"in","msg":{"type":"thinking_delta","id":"p1","delta":"..."}}
```

At about 5 MB the file moves to `hermes-events.jsonl.1` (replacing an older one). Off by default, costing one flag check per message. The path is printed to stderr at start. The log holds what you typed and what Hermes said: don't share it blindly.

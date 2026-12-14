// Browser-only stand-in for the Tauri shell and the Hermes bridge, for UI work and screenshots.
// Loaded by shell.ts when the page is not running inside Tauri. URL parameters pick a scenario:
//   ?hermes=missing|starting|first|failed   Hermes is not ready: the status card in the bar
//   ?offer=1       Hermes is ready and offers to copy the model and keys from the user's own Hermes
//   ?ctx=0.62      context fullness
//   ?thinking=high the reasoning effort Hermes reports (the level button shows once it does)
//   ?nothinking=1  Hermes reports no reasoning effort: the level button stays hidden
//   ?theme=snow    a face theme; ?eye=pink or ?eye=custom&hex=ff8800 an eye colour
//   ?noroom=1      the pill is against the screen edge: no strip for the meter while typing
//   ?altgr=1       the keyboard layout has AltGr (Settings offers Ctrl+Shift)
//   ?taken=action2 a hotkey another app already registered
//   ?long=1        transcript with long paths, unbroken text, code and a table
//   ?many=1        forty extra archived threads
//   ?empty=1       no History entries
//   ?demo=thinking|tools|reply|long   opens the bar and sends a prompt by itself, then plays a
//                  scripted reply with real timing (reasoning, tool steps, streamed text);
//                  add &noauto to wait for your own first send instead
//   ?ask=1         a prompt containing "clean up" shows a Hermes permission prompt
//   ?hermesdown=1, ?notasks=1   Settings > Model, Tasks, Add-ons: see mockadmin.ts
import type { Command, HermesState, HistoryEntry, ThinkingLevel, TranscriptItem } from "./protocol.ts";
import { appearanceOf, customColourOf, eyeColourOf, themeOf } from "./appearance.ts";
import { defaultSettings } from "./defaults.ts";
import type { Settings } from "./settings.ts";
import { createMockAdmin } from "./mockadmin.ts";
import type { Shape, ShellImpl } from "./shell.ts";

type Handler = (payload: unknown) => void;

const params = new URLSearchParams(location.search);
const now = Date.UTC(2026, 10, 11, 12);

const SAMPLE_TRANSCRIPT: TranscriptItem[] = [
	{ kind: "user", id: "u1", text: "What's the quickest way to convert a PNG folder to WebP on Windows?", images: 0, at: now - 600_000 },
	{
		kind: "tool",
		id: "t1",
		name: "terminal",
		summary: "Get-Command cwebp",
		ok: true,
		detail: "CommandType Name  Version\n----------- ----  -------\nApplication cwebp.exe 1.4.0",
		at: now - 590_000,
	},
	{
		kind: "assistant",
		id: "a1",
		text: "You already have `cwebp`. From the folder, run:\n\n```powershell\nGet-ChildItem *.png | ForEach-Object { cwebp -q 82 $_ -o ($_.BaseName + '.webp') }\n```\n\nQuality 82 keeps text sharp at about a third of the size.",
		at: now - 580_000,
	},
	{ kind: "notice", id: "n1", text: "Remembered: Prefers WebP at quality 82 for screenshots", at: now - 570_000 },
	{ kind: "user", id: "u2", text: "thanks!", images: 0, at: now - 60_000 },
	{ kind: "assistant", id: "a2", text: "Any time.", at: now - 58_000 },
];

const SAMPLE_HISTORY: HistoryEntry[] = [
	{ id: "cur", kind: "thread", title: "What's the quickest way to convert a PNG folder to WebP on Windows?", updatedAt: now - 58_000, current: true },
	{ id: "act1", kind: "action", title: "Fix grammar: Thanks for the quick turnaround, I'll loop in…", updatedAt: now - 7_200_000, current: false },
	{ id: "old1", kind: "thread", title: "Draft a polite reply declining the Thursday meeting", updatedAt: now - 85_000_000, current: false },
	{ id: "old2", kind: "thread", title: "Why does my laptop fan spin up when the lid is closed?", updatedAt: now - 3 * 86_400_000, current: false },
];

const LONG_REPLY = `## Files ready for review

Here is a long path: C:\\Users\\Sam\\Documents\\${"project-with-a-long-name".repeat(12)}.md

[Read the reference](https://example.com/${"reference".repeat(30)})

${"Unbroken".repeat(45)}

\`\`\`typescript
const path = "${"long-path/".repeat(35)}";
\`\`\`

| File | Result |
| --- | --- |
| ${"filename".repeat(30)} | Ready |

All files are ready. Review the changes before continuing.`;

const EXPLAIN =
	"**Idempotent** means doing it twice has the same effect as doing it once.\n\n- Setting a light switch to *on* is idempotent.\n- Flipping it is not: the second flip undoes the first.";

const REPLY =
	"Sure. Press **Win+Shift+S**, drag over the area, and the capture lands on your clipboard. Paste it into Paint or any chat window to save or share it.";

/** The window region as a CSS clip on the stage (shapes are in window px; the stage sits `side`
 * px in from the window's left edge when the pill is on the left). */
function clipToShapes({ side = 0, shapes }: { side?: number; shapes: Shape[] }, alignRight: boolean) {
	const stage = document.querySelector<HTMLElement>(".stage");
	if (!stage) return;
	const dx = alignRight ? 0 : side;
	const rect = ({ x, y, w, h, r = 0 }: Shape) => {
		const q = Math.min(r, w / 2, h / 2);
		const [l, t] = [x - dx, y];
		return `M ${l + q} ${t} H ${l + w - q} A ${q} ${q} 0 0 1 ${l + w} ${t + q} V ${t + h - q} A ${q} ${q} 0 0 1 ${l + w - q} ${t + h} H ${l + q} A ${q} ${q} 0 0 1 ${l} ${t + h - q} V ${t + q} A ${q} ${q} 0 0 1 ${l + q} ${t} Z`;
	};
	stage.style.clipPath = `path(nonzero, "${shapes.map(rect).join(" ")}")`;
}


/** Reasoning prose for the demos and the normal mock replies, one paragraph per burst. */
const THOUGHTS = [
	"The question is how to take a screenshot of just part of the screen on Windows. The quickest route is the Snipping Tool shortcut, Windows plus Shift plus S, which dims the screen and lets them drag a rectangle.",
	"I should check whether they want the file saved or only copied. By default the capture goes to the clipboard and a small notification offers to open it, so pasting into Paint or a chat window works at once.",
	"There is also the Print Screen key, which grabs everything, and Alt plus Print Screen for the active window. Those are worth a short mention but they are not what was asked, so the answer should stay short.",
	"Before answering it may be worth looking at what is actually on disk, because the folder they mentioned could already hold older captures. Listing it first costs very little and avoids guessing at names.",
	"If a file is missing I should say so plainly instead of inventing its contents. A failed read is useful information: it tells me the path is wrong, and I can ask or try the neighbouring folder.",
	"Tone: friendly, one short paragraph, bold only the shortcut itself. No headings, no list. They asked a quick question and expect a quick answer they can act on without scrolling.",
	"Let me double check the shortcut once more. Win, Shift, S opens the overlay in Windows ten and eleven. On older builds it needs the Snip and Sketch app, but that is rare enough to leave out.",
	"One more consideration is accessibility: the shortcut works with the keyboard alone, and the overlay can also be started from the Start menu. I will keep the focus on the keyboard route, since that is what they use.",
];

const DEMO_ANSWER = "Here is what I found. Three of the four steps worked, and the last one failed because the notes file was missing, so I worked from the folder listing instead.\n\n## What is in the folder\n\n- **12 PNG files**, about 4.1 MB in total\n- **2 older captures** from last month that you can probably delete\n- No `notes.txt`, which is why the read failed\n\n## What I would do next\n\n1. Convert the PNGs to WebP at quality 82; text stays sharp at about a third of the size.\n2. Move the two old captures to the Recycle Bin.\n3. Keep the originals for a week in case something looks off.\n\n```powershell\nGet-ChildItem *.png | ForEach-Object { cwebp -q 82 $_ -o ($_.BaseName + '.webp') }\n```\n\nSay the word and I will run the conversion; nothing has been changed yet.";

type DemoBeat =
	| { think: number }
	| { tool: string; summary: string; ms: number; ok: boolean; failed?: string; image?: string }
	| { text: string; msPerWord: number };

/** A stand-in for the thumbnail the shell sends under a computer-use step. */
const SCREENSHOT = `data:image/svg+xml;utf8,${encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="320" height="180"><rect width="320" height="180" fill="#2b3340"/><rect x="24" y="20" width="200" height="120" rx="6" fill="#e8ecf2"/><rect x="24" y="20" width="200" height="16" rx="6" fill="#8fa3bf"/><rect x="236" y="20" width="60" height="120" rx="6" fill="#465266"/></svg>')}`;

const DEMOS: Record<string, DemoBeat[]> = {
	thinking: [{ think: 7000 }, { text: REPLY, msPerWord: 45 }],
	tools: [
		{ think: 2500 },
		{ tool: "ls", summary: "C:\\Users\\Sam\\Pictures\\Screenshots", ms: 1400, ok: true },
		{ think: 2000 },
		{ tool: "powershell", summary: "Get-ChildItem *.png | Measure-Object Length -Sum", ms: 1900, ok: true },
		{ think: 1800 },
		{ tool: "read", summary: "C:\\Users\\Sam\\Pictures\\notes.txt", ms: 1100, ok: false, failed: "File not found: C:\\Users\\Sam\\Pictures\\notes.txt" },
		{ think: 1600 },
		{ text: DEMO_ANSWER, msPerWord: 40 },
	],
	// Hermes using the computer: the eyes look at the screen; the step carries a small screenshot.
	computer: [
		{ think: 1800 },
		{ tool: "computer_use", summary: "capture", ms: 2200, ok: true, image: SCREENSHOT },
		{ think: 1200 },
		{ tool: "computer_use", summary: "click [412, 230]", ms: 1800, ok: true },
		{ think: 1200 },
		{ tool: "computer_use", summary: "type \"hello\"", ms: 1600, ok: true },
		{ text: "I opened Notepad and typed it for you.", msPerWord: 60 },
	],
	reply: [{ think: 2200 }, { text: DEMO_ANSWER, msPerWord: 55 }],
	long: [{ think: 30_000 }, { text: REPLY, msPerWord: 45 }],
};

/** A small repeatable "random" so demo timing is the same every run. */
function lcg(seed: number) {
	let x = seed >>> 0;
	return () => (x = (Math.imul(x, 1664525) + 1013904223) >>> 0) / 2 ** 32;
}

export function createMockShell(): ShellImpl {
	const handlers = new Map<string, Set<Handler>>();
	const emit = (event: string, payload: unknown) => {
		for (const h of handlers.get(event) ?? []) h(payload);
	};

	// For the motion check: feed shell events (the `ui` gaze report, caret) from the page.
	(window as unknown as { __mockEmit?: typeof emit }).__mockEmit = emit;
	let settings: Settings = defaultSettings();
	const size = params.get("size");
	if (size === "medium" || size === "large") settings = { ...settings, eyes: { ...settings.eyes, size } };
	// ?theme=snow and ?eye=pink (or ?eye=custom&hex=ff8800) preview a theme and an eye colour.
	const theme = themeOf(params.get("theme"));
	const eye = eyeColourOf(params.get("eye"));
	settings = { ...settings, eyes: { ...settings.eyes, theme, eyeColour: eye, customColour: customColourOf(`#${params.get("hex") ?? ""}`) } };
	// ?hair=bun&hairhex=d8b46a&mustache=handlebar&beard=full&lashes=feminine&brows=arched previews Appearance.
	const hex = (k: string) => (params.has(k) ? `#${params.get(k)}` : null);
	settings = {
		...settings,
		appearance: appearanceOf({ avatar: params.get("avatar"), bodyBuild: params.get("build"), bodyOutfit: params.get("outfit"), headwear: params.get("headwear") ?? "helmet", headSize: params.has("headsize") ? Number(params.get("headsize")) : null, headBeard: params.get("headbeard") !== "off", hair: params.get("hair"), hairColour: hex("hairhex"), mustache: params.get("mustache"), mustacheColour: hex("mustachehex"), beard: params.get("beard"), beardColour: hex("beardhex"), lashes: params.get("lashes"), lashColour: hex("lashhex"), brows: params.get("brows"), browColour: hex("browhex"), mouth: params.get("mouth") ?? undefined, nose: params.get("nose") ?? undefined, skin: hex("skinhex") }),
	};
	// ?left puts the pill on the left half of the screen, ?low in the lower part.
	const layout = { alignRight: !params.has("left"), above: params.has("low"), room: !params.has("noroom") };

	// Where Hermes is: ready, unless ?hermes= says otherwise.
	const hermesParam = params.get("hermes");
	const status: HermesState =
		hermesParam === "missing"
			? { state: "missing", installUrl: "https://hermes-agent.nousresearch.com/docs/getting-started/installation" }
			: hermesParam === "starting"
				? { state: "starting", firstRun: false }
				: hermesParam === "first"
					? { state: "starting", firstRun: true }
					: hermesParam === "failed"
						? { state: "failed", message: "hermes-acp exited unexpectedly (code 1).", retryInMs: 5000 }
						: { state: "ready", version: "0.23.6" };
	let credentialsCopied = false;
	const settingsAdmin = createMockAdmin(
		() => emit("hermes", { type: "settings_changed" }),
		(line) => emit("hermes", { type: "install_progress", line }),
	);
	let pendingAsk: ((optionId: string | null) => void) | null = null;

	const ctx = Number(params.get("ctx") ?? "0.23");
	let thinkingLevel: ThinkingLevel = params.get("thinking") ?? "medium";
	const THINKING_LEVELS: ThinkingLevel[] = ["default", "none", "low", "medium", "high"];
	let timers: ReturnType<typeof setTimeout>[] = [];
	let streaming: string | null = null;

	/** What the shell says when it starts, and to a window that opens later. */
	const announce = () => {
		emit("hermes", { type: "status", ...status });
		if (status.state !== "ready") return;
		if (!params.has("nothinking")) emit("hermes", { type: "thinking_changed", level: thinkingLevel, levels: THINKING_LEVELS });
		emit("hermes", { type: "model_changed", model: "opencode-go:glm-5.4" });
		emit("hermes", { type: "context", tokens: Math.round(ctx * 200_000), contextWindow: 200_000, percent: ctx * 100 });
	};

	let demoPlayed = false;
	// ?demo=...: open the bar and send a prompt, as a person would, once the page is up.
	const demoName = params.get("demo");
	if (demoName && DEMOS[demoName] && !params.has("noauto")) {
		let tries = 0;
		const timer = setInterval(() => {
			if (++tries > 100) return clearInterval(timer);
			const open = document.querySelector<HTMLElement>('button[aria-label="Open Odysseus"]');
			const box = document.querySelector<HTMLTextAreaElement | HTMLInputElement>('[aria-label="Message"]');
			if (open && !box) open.click();
			if (!box) return;
			clearInterval(timer);
			// A moment for the bar to settle and Hermes to say ready.
			setTimeout(() => {
				box.focus();
				box.value = "How do I take a screenshot of part of the screen?";
				box.dispatchEvent(new Event("input", { bubbles: true }));
				box.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", code: "Enter", bubbles: true }));
			}, 1200);
		}, 200);
	}
	const stream = (id: string) => {
		timers.forEach(clearTimeout);
		timers = [];
		streaming = id;
		emit("hermes", { type: "thinking", id });
		// A little reasoning first, as a model with thinking on would send.
		const thought = THOUGHTS[(id.length + (params.get("thinking") ?? "").length) % THOUGHTS.length].split(/(?<= )/);
		for (let i = 0, at = 150; i < 6; i++, at += 110) {
			const chunk = thought.slice(i * 4, i * 4 + 4).join("");
			timers.push(setTimeout(() => emit("hermes", { type: "thinking_delta", id, delta: chunk }), at));
		}
		const words = REPLY.split(/(?<= )/);
		let t = 900;
		for (const word of words) {
			timers.push(setTimeout(() => emit("hermes", { type: "text_delta", id, delta: word }), t));
			t += 45;
		}
		timers.push(
			setTimeout(() => {
				streaming = null;
				emit("hermes", { type: "reply_end", id, text: REPLY, aborted: false });
				emit("hermes", { type: "context", tokens: Math.round((ctx + 0.01) * 200_000), contextWindow: 200_000, percent: (ctx + 0.01) * 100 });
			}, t + 100),
		);
	};

	/** ?demo=...: a scripted reply with realistic timing (see DEMOS). */
	const playDemo = (id: string, name: string) => {
		timers.forEach(clearTimeout);
		timers = [];
		streaming = id;
		const rand = lcg(name.length * 7919);
		const at = (ms: number, fn: () => void) => timers.push(setTimeout(fn, ms));
		let t = 0;
		let paragraph = 0;
		let toolNo = 0;
		emit("hermes", { type: "thinking", id });
		for (const beat of DEMOS[name] ?? DEMOS.thinking) {
			if ("think" in beat) {
				const end = t + beat.think;
				let words = THOUGHTS[paragraph++ % THOUGHTS.length].split(/(?<= )/);
				let w = 0;
				while (t < end) {
					let delta = "";
					for (let k = 1 + Math.floor(rand() * 3); k > 0; k--) {
						if (w >= words.length) {
							words = THOUGHTS[paragraph++ % THOUGHTS.length].split(/(?<= )/);
							w = 0;
							delta += "\n\n";
						}
						delta += words[w++];
					}
					at(t, () => emit("hermes", { type: "thinking_delta", id, delta }));
					t += 60 + rand() * 90;
				}
			} else if ("tool" in beat) {
				const toolCallId = `demo-tool-${toolNo++}`;
				const start = t;
				at(start, () => emit("hermes", { type: "tool_start", id, toolCallId, name: beat.tool, summary: beat.summary }));
				t += beat.ms;
				at(t, () => {
					emit("hermes", { type: "tool_end", id, toolCallId, ok: beat.ok, summary: beat.failed ?? beat.summary, image: beat.image });
					emit("hermes", { type: "thinking", id });
				});
				t += 150;
			} else {
				for (const word of beat.text.split(/(?<=[ \n])/)) {
					at(t, () => emit("hermes", { type: "text_delta", id, delta: word }));
					t += beat.msPerWord;
				}
				const text = beat.text;
				at(t + 100, () => {
					streaming = null;
					emit("hermes", { type: "reply_end", id, text, aborted: false });
				});
			}
		}
	};

	const handleSend = (message: Command) => {
		if (message.type === "prompt") {
			const demo = params.get("demo");
			if (demo && DEMOS[demo] && !demoPlayed) {
				demoPlayed = true;
				playDemo(message.id, demo);
			} else if (/\bremember\b/i.test(message.text)) rememberReply(message.id);
			else if (params.has("ask") && /\bclean up\b/i.test(message.text)) askReply(message.id);
			else stream(message.id);
		}
		if (message.type === "cancel" && streaming) {
			timers.forEach(clearTimeout);
			timers = [];
			// Like the bridge: a cancelled reply still ends with reply_end.
			emit("hermes", { type: "reply_end", id: streaming, text: "", aborted: true });
			streaming = null;
		}
		if (message.type === "set_thinking") {
			thinkingLevel = message.level;
			emit("hermes", { type: "thinking_changed", level: thinkingLevel, levels: THINKING_LEVELS });
		}
	};

	const deleted = new Set<string>();
	const handleCall = (message: Command): unknown => {
		switch (message.type) {
			case "set_thinking":
				handleSend(message);
				return null;
			case "transcript":
				return params.has("long") ? [...SAMPLE_TRANSCRIPT, { kind: "assistant", id: "long", text: LONG_REPLY, at: now }] : SAMPLE_TRANSCRIPT;
			case "history_list":
				return (params.has("empty") ? [] : params.has("many") ? [...SAMPLE_HISTORY, ...Array.from({ length: 40 }, (_, i) => ({ ...SAMPLE_HISTORY[2], id: `archive-${i}`, title: `Archive ${i + 1}: ${"LongProjectPath".repeat(12)}`, updatedAt: now - (i + 4) * 86400000 }))] : SAMPLE_HISTORY).filter((h) => !deleted.has(h.id)).filter((h) => !message.query || h.title.toLowerCase().includes(message.query.toLowerCase()));
			case "history_read":
				return params.has("long") ? [...SAMPLE_TRANSCRIPT, { kind: "assistant", id: "long", text: LONG_REPLY, at: now }] : SAMPLE_TRANSCRIPT;
			case "history_delete":
				deleted.add(message.sessionId);
				return undefined;
			case "history_restore":
				setTimeout(() => emit("hermes", { type: "thread_changed", reason: "restore", sessionId: message.sessionId, title: null }), 10);
				return undefined;
			case "clear":
				setTimeout(() => emit("hermes", { type: "thread_changed", reason: "clear", sessionId: "new", title: null }), 10);
				return undefined;
			case "credentials_offer":
				return { available: params.has("offer") && !credentialsCopied };
			case "credentials_copy":
				credentialsCopied = true;
				return undefined;
			case "restart":
				setTimeout(announce, 300);
				return undefined;
			default:
				return settingsAdmin(message);
		}
	};

	/** A reply that ends with a notice, as when Hermes saves a memory ("remember …" prompts). */
	const rememberReply = (id: string) => {
		emit("hermes", { type: "thinking", id });
		timers.push(
			setTimeout(() => {
				const text = "Noted.";
				emit("hermes", { type: "text_delta", id, delta: text });
				emit("hermes", { type: "reply_end", id, text, aborted: false });
				emit("hermes", { type: "notice", text: "Remembered: signs off work emails with “Cheers, Sam”", at: Date.now() });
			}, 600),
		);
	};

	/** A tool call that waits for the user's choice ("clean up" prompts, with ?ask=1). */
	const askReply = (id: string) => {
		emit("hermes", { type: "thinking", id });
		const toolCallId = "t-ask";
		const summary = "Remove-Item $HOME\\Downloads\\*.tmp";
		timers.push(
			setTimeout(() => {
				emit("hermes", { type: "tool_start", id, toolCallId, name: "terminal", summary });
				emit("hermes", {
					type: "permission",
					requestId: "r-ask",
					id,
					title: "Run a terminal command?",
					detail: summary,
					options: [
						{ id: "allow_once", label: "Allow once", kind: "allow" },
						{ id: "allow_session", label: "Allow for this session", kind: "allow" },
						{ id: "allow_always", label: "Always allow", kind: "allow" },
						{ id: "deny", label: "Deny", kind: "deny" },
					],
				});
				pendingAsk = (optionId) => {
					pendingAsk = null;
					const ok = optionId !== null && optionId !== "deny";
					emit("hermes", { type: "permission_closed", requestId: "r-ask" });
					emit("hermes", { type: "tool_end", id, toolCallId, ok, summary });
					const text = ok ? "Done. I removed 14 temporary files from Downloads." : "Okay, I left them alone.";
					emit("hermes", { type: "text_delta", id, delta: text });
					emit("hermes", { type: "reply_end", id, text, aborted: !ok });
				};
			}, 500),
		);
	};

	/** What the shell does for an action hotkey (SPEC §6), with a canned result. */
	let actionCount = 0;
	const action = (slot: number, selection = "idempotent") => {
		const spec = settings.actions[slot - 1];
		if (!spec) return;
		if (!selection) {
			emit("ui", { kind: "action_error", slot, name: spec.name, message: "Select some text first" });
			return;
		}
		actionCount += 1;
		const id = `action-${actionCount}`;
		emit("ui", { kind: "action_started", id, slot, name: spec.name, output: spec.output });
		if (spec.output === "agent") return stream(id);
		const words = EXPLAIN.split(/(?<= )/);
		let t = 700;
		for (const word of words) {
			timers.push(setTimeout(() => emit("hermes", { type: "action_delta", id, delta: word }), t));
			t += 35;
		}
		timers.push(
			setTimeout(() => emit("hermes", { type: "action_end", id, text: EXPLAIN, output: spec.output, aborted: false }), t + 50),
		);
	};

	// The shell's hotkey hints, in the browser: Ctrl+Alt held on its own for 450 ms.
	let hintTimer: ReturnType<typeof setTimeout> | undefined;
	let hintShown = false;
	const endHint = () => {
		clearTimeout(hintTimer);
		hintTimer = undefined;
		if (hintShown) emit("ui", { kind: "hotkey_hint", show: false });
		hintShown = false;
	};
	window.addEventListener("keydown", (e) => {
		const prefixOnly = e.ctrlKey && e.altKey && !e.shiftKey && !e.metaKey && (e.key === "Control" || e.key === "Alt");
		if (!prefixOnly) return endHint();
		if (hintTimer === undefined && !hintShown) {
			hintTimer = setTimeout(() => {
				hintShown = true;
				emit("ui", { kind: "hotkey_hint", show: true });
			}, 450);
		}
	});
	window.addEventListener("keyup", endHint);
	window.addEventListener("blur", endHint);

	// Hooks for the screenshot script: fire shell `ui` events or Hermes events by hand.
	(window as unknown as { __odysseusMock: unknown }).__odysseusMock = {
		ui: (event: unknown) => emit("ui", event),
		hermes: (event: unknown) => emit("hermes", event),
		action,
	};

	return {
		async invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
			const message = args?.message as Command | undefined;
			switch (command) {
				case "hermes_send":
					if (message) handleSend(message);
					return undefined as T;
				case "hermes_call":
					await new Promise((r) => setTimeout(r, 120));
					return (message ? handleCall(message) : undefined) as T;
				case "hermes_answer": {
					const answer = args?.answer as { requestId: string; optionId: string | null } | undefined;
					if (answer) pendingAsk?.(answer.optionId);
					return undefined as T;
				}
				case "hermes_status":
					return status as T;
				case "hermes_home":
					return "C:\\Users\\Sam\\AppData\\Roaming\\odysseus\\hermes" as T;
				case "hermes_open_home":
					return undefined as T;
				case "settings_get":
					return structuredClone(settings) as T;
				case "settings_set":
					// Like the real shell, which gets them as JSON (a Svelte state proxy can't be cloned).
					settings = JSON.parse(JSON.stringify(args?.settings)) as Settings;
					emit("settings_changed", settings);
					return structuredClone(settings) as T;
				case "settings_reset": {
					const d = defaultSettings();
					const s = settings;
					const scope = String(args?.scope);
					const fields: Record<string, (keyof Settings)[]> = {
						actions: ["actions"],
						keys: ["hotkeys", "leaderKey"],
						app: ["launchAtLogin", "newChatOnLaunch", "updates"],
					};
					if (scope === "all") settings = d;
					else if (scope === "appearance") settings = { ...s, appearance: d.appearance, eyes: { ...d.eyes, positions: s.eyes.positions } };
					else if (fields[scope]) settings = { ...s, ...Object.fromEntries(fields[scope].map((k) => [k, d[k]])) };
					else throw `unknown settings scope: ${scope}`;
					emit("settings_changed", settings);
					return structuredClone(settings) as T;
				}
				case "pill_reset_position":
					settings = { ...settings, eyes: { ...settings.eyes, positions: {} } };
					emit("settings_changed", settings);
					return structuredClone(settings) as T;
				case "hotkeys_status": {
					const taken = params.get("taken");
					const binding = taken?.startsWith("action") ? settings.hotkeys.actions[Number(taken.slice(6)) - 1] : undefined;
					return { failed: taken ? [{ name: taken, binding: binding ?? "", error: "already registered" }] : [] } as T;
				}
				case "hotkeys_altgr": {
					const altGr = params.has("altgr");
					const conflicts = altGr
						? ["summon", "askSelection", "screenshot", "clear", "cycleThinking"].filter((k) =>
								/^ctrl\+alt\+/i.test(settings.hotkeys[k as "summon"]),
							)
						: [];
					return { altGr, keys: altGr ? ["Q", "E", "2", "3"] : [], conflicts, suggestion: "Ctrl+Shift" } as T;
				}
				case "update_status":
					return (params.has("update") ? { state: "ready", version: "0.2.0" } : { state: "idle" }) as T;
				case "update_check":
					await new Promise((r) => setTimeout(r, 600));
					return { state: "idle" } as T;
				case "update_restart":
					return undefined as T;
				case "gaze_follow":
					// The browser only sees the pointer over the page: follow that.
					window.onpointermove = args?.on ? (e: PointerEvent) => emit("ui", { kind: "gaze", x: e.clientX, y: e.clientY }) : null;
					return undefined as T;
				case "now_line":
					return { app: "Code.exe", windowTitle: "main.rs - odysseus" } as T;
				case "window_shape":
					// ?clip cuts the page to the shapes, as Windows' window region does (window.rs
					// `set_shape`), so anything the real window would cut off is cut off here too.
					if (params.has("clip")) clipToShapes(args as { side?: number; shapes: Shape[] }, layout.alignRight);
					return layout as T;
				case "window_layout":
					return layout as T;
				default:
					return undefined as T;
			}
		},
		async listen<T>(event: string, handler: (payload: T) => void) {
			const set = handlers.get(event) ?? new Set();
			set.add(handler as Handler);
			handlers.set(event, set);
			if (event === "hermes") setTimeout(announce, 30);
			return () => set.delete(handler as Handler);
		},
	};
}

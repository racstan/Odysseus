import { beforeEach, expect, mock, test } from "bun:test";
import type { Event as HermesEvent } from "../src/lib/protocol.ts";

// The main window's state, with the Tauri bridge faked: `invoke` is recorded and `listen` handlers
// are kept so a test can play Hermes events into the state.
(globalThis as unknown as { window: unknown }).window = {
	__TAURI_INTERNALS__: {},
	matchMedia: () => ({ matches: false, addEventListener() {} }),
};
const store = new Map<string, string>();
(globalThis as unknown as { localStorage: unknown }).localStorage = {
	getItem: (k: string) => store.get(k) ?? null,
	setItem: (k: string, v: string) => void store.set(k, v),
};

type Call = { command: string; args?: Record<string, unknown> };
let calls: Call[] = [];
const listeners = new Map<string, ((payload: unknown) => void)[]>();
const results: Record<string, unknown> = {};

mock.module("@tauri-apps/api/core", () => ({
	invoke: async (command: string, args?: Record<string, unknown>) => {
		calls.push({ command, args });
		return results[command];
	},
}));
mock.module("@tauri-apps/api/event", () => ({
	listen: async (name: string, handler: (event: { payload: unknown }) => void) => {
		const list = listeners.get(name) ?? [];
		list.push((payload) => handler({ payload }));
		listeners.set(name, list);
		return () => {};
	},
}));

const { MainState } = await import("../src/main/state.svelte.ts");

const hermes = (event: HermesEvent) => {
	for (const h of listeners.get("hermes") ?? []) h(event);
};
const sent = () => calls.filter((c) => c.command === "hermes_send").map((c) => (c.args as { message: { type: string } }).message);

async function ready() {
	const app = new MainState();
	await app.init();
	return app;
}

beforeEach(() => {
	calls = [];
	listeners.clear();
	store.clear();
	for (const key of Object.keys(results)) delete results[key];
	results.settings_get = { eyes: { size: "small", hidden: false, autoCollapse: true, collapseSeconds: 30 }, appearance: {}, actions: [], hotkeys: {} };
	results.hermes_status = null;
});

test("the bar cannot send until Hermes is ready", async () => {
	const app = await ready();
	expect(app.needsHermes).toBe(false);
	hermes({ type: "status", state: "starting", firstRun: true });
	expect(app.needsHermes).toBe(true);
	hermes({ type: "status", state: "failed", message: "boom", retryInMs: null });
	expect(app.needsHermes).toBe(true);
	results.hermes_call = { available: false };
	hermes({ type: "status", state: "ready", version: "0.23.6" });
	expect(app.needsHermes).toBe(false);
});

test("a status that came before the window listened is fetched", async () => {
	results.hermes_status = { state: "missing", installUrl: "https://example.com/install" };
	const app = await ready();
	await Promise.resolve();
	expect(app.hermes).toEqual({ state: "missing", installUrl: "https://example.com/install" });
});

test("the thinking level shows once Hermes reports it, and cycles through its levels", async () => {
	const app = await ready();
	expect(app.thinkingLevel).toBeNull();
	await app.cycleThinking();
	expect(sent()).toEqual([]);
	hermes({ type: "thinking_changed", level: "low", levels: ["none", "low", "high"] });
	expect(app.thinkingLevel).toBe("low");
	await app.cycleThinking();
	expect(calls.at(-1)).toEqual({ command: "hermes_call", args: { message: { type: "set_thinking", level: "high" } } });
	// The level changes when Hermes confirms it, not on the key; a toast says the new level.
	expect(app.thinkingLevel).toBe("low");
	expect(app.toast?.text).toBe("Thinking level: high");
	hermes({ type: "thinking_changed", level: "high", levels: ["none", "low", "high"] });
	expect(app.thinkingLevel).toBe("high");
});

test("a thinking level Hermes refuses (busy with a reply) says why and leaves the reply alone", async () => {
	const app = await ready();
	hermes({ type: "thinking_changed", level: "low", levels: ["none", "low", "high"] });
	app.reply = { id: "p1", kind: "prompt", text: "", done: false, aborted: false, tools: [] };
	app.busy = true;
	results.hermes_call = Promise.reject(new Error("Reasoning effort changes apply when the session is idle"));
	await app.cycleThinking();
	expect(app.toast?.text).toContain("apply when the session is idle");
	expect(app.thinkingLevel).toBe("low");
	expect(app.reply?.error).toBeUndefined();
	expect(app.busy).toBe(true);
});

test("New chat waits for Hermes: one call, and the button is busy until it answers", async () => {
	const app = await ready();
	let answer = () => {};
	results.hermes_call = new Promise<void>((resolve) => (answer = resolve));
	const first = app.clear();
	await Promise.resolve();
	expect(app.clearing).toBe(true);
	// A second click while it waits does nothing.
	await app.clear();
	expect(calls.filter((c) => c.command === "hermes_call")).toHaveLength(1);
	answer();
	await first;
	expect(app.clearing).toBe(false);
	expect(app.toast?.text).toBe("Started a new thread");
});

test("a New chat Hermes refuses leaves the button ready again", async () => {
	const app = await ready();
	results.hermes_call = Promise.reject(new Error("boom"));
	await app.clear();
	expect(app.clearing).toBe(false);
	expect(app.toast?.text).toContain("boom");
});

test("a permission prompt is answered with the option picked, or dismissed with Esc", async () => {
	const app = await ready();
	app.reply = { id: "p1", kind: "prompt", text: "", done: false, aborted: false, tools: [] };
	app.busy = true;
	hermes({
		type: "permission",
		requestId: "r1",
		id: "p1",
		title: "Run a command?",
		options: [
			{ id: "allow_once", label: "Allow once", kind: "allow" },
			{ id: "deny", label: "Deny", kind: "deny" },
		],
	});
	const ask = app.reply?.permissions?.[0];
	expect(ask?.title).toBe("Run a command?");
	await app.decidePermission(ask!, "allow_once");
	expect(calls.at(-1)).toEqual({ command: "hermes_answer", args: { answer: { requestId: "r1", optionId: "allow_once" } } });
	expect(ask?.decided).toEqual({ optionId: "allow_once", label: "Allow once" });

	hermes({ type: "permission", requestId: "r2", id: "p1", title: "Another?", options: [{ id: "allow_once", label: "Allow once", kind: "allow" }] });
	await app.escape();
	expect(calls.at(-1)).toEqual({ command: "hermes_answer", args: { answer: { requestId: "r2", optionId: null } } });
	expect(app.busy).toBe(true);
	hermes({ type: "permission_closed", requestId: "r2" });
	expect(app.reply?.permissions?.map((a) => a.requestId)).toEqual(["r1"]);
});

test("Esc cancels a running reply, then hides the bar", async () => {
	const app = await ready();
	app.busy = true;
	await app.escape();
	expect(sent()).toEqual([{ type: "cancel" }]);
});

test("Stop says Stopping… until the reply ends, and more presses send nothing more", async () => {
	const app = await ready();
	app.reply = { id: "p1", kind: "prompt", text: "", done: false, aborted: false, tools: [] };
	app.busy = true;
	expect(app.replyStatus).toBe(null);
	await app.stop();
	await app.stop();
	await app.escape();
	expect(sent()).toEqual([{ type: "cancel" }]);
	expect(app.stopping).toBe(true);
	expect(app.replyStatus).toBe("Stopping…");
	hermes({ type: "reply_end", id: "p1", text: "", aborted: true });
	expect(app.stopping).toBe(false);
	expect(app.replyStatus).toBe(null);
	// A reply picked up after a reconnect stops like any other.
	hermes({ type: "reply_resumed", id: "p1", text: "so far" });
	app.busy = true;
	app.stopAsked = null;
	await app.stop();
	expect(sent()).toEqual([{ type: "cancel" }, { type: "cancel" }]);
});

test("a steer says Steering… on its way, then that Hermes took it", async () => {
	const app = await ready();
	app.reply = { id: "p1", kind: "prompt", text: "", done: false, aborted: false, tools: [], startedAt: 1, ask: { text: "first", images: 0 } };
	app.busy = true;
	const steering = app.submit("make it cats");
	await new Promise((r) => setTimeout(r, 0));
	await steering;
	expect(app.steersSending).toBe(0);
	expect(app.replyStatus).toBe("Steered: Hermes reads it after its current step");
	await app.stop();
	expect(app.replyStatus).toBe("Stopping…");
});

test("a reply streams in and ends; an error shows under it", async () => {
	const app = await ready();
	app.reply = { id: "p1", kind: "prompt", text: "", done: false, aborted: false, tools: [] };
	hermes({ type: "text_delta", id: "p1", delta: "Hel" });
	hermes({ type: "text_delta", id: "p1", delta: "lo" });
	expect(app.reply?.text).toBe("Hello");
	hermes({ type: "reply_end", id: "p1", text: "Hello", aborted: false });
	expect(app.reply?.done).toBe(true);
	expect(app.busy).toBe(false);

	app.reply = { id: "p2", kind: "prompt", text: "", done: false, aborted: false, tools: [] };
	hermes({ type: "error", id: "p2", errorKind: "model", message: "rate limited" });
	expect(app.reply?.error).toEqual({ kind: "model", message: "rate limited" });
});

test("the credentials offer is asked once, and never shows key values", async () => {
	results.hermes_call = { available: true };
	const app = await ready();
	hermes({ type: "status", state: "ready", version: "0.23.6" });
	await new Promise((r) => setTimeout(r, 0));
	expect(app.offerOpen).toBe(true);
	expect(calls.some((c) => c.command === "hermes_call" && (c.args as { message: { type: string } }).message.type === "credentials_offer")).toBe(true);
	app.dismissOffer();
	expect(app.offerOpen).toBe(false);
	hermes({ type: "status", state: "failed", message: "x", retryInMs: null });
	hermes({ type: "status", state: "ready", version: "0.23.6" });
	await new Promise((r) => setTimeout(r, 0));
	expect(app.offerOpen).toBe(false);
	// An auth error points at the same offer again.
	hermes({ type: "error", errorKind: "auth", message: "no key" });
	await new Promise((r) => setTimeout(r, 0));
	expect(app.offerOpen).toBe(true);
});

test("a message sent while a reply runs steers it: the reply keeps its id", async () => {
	const app = await ready();
	app.reply = { id: "p1", kind: "prompt", text: "Hel", done: false, aborted: false, tools: [], startedAt: 1, ask: { text: "first", images: 0 } };
	app.busy = true;
	await app.submit("make it cats");
	expect(app.reply?.id).toBe("p1");
	expect(app.reply?.steers).toEqual(["make it cats"]);
	const message = sent().at(-1) as { type: string; id: string };
	expect(message.type).toBe("prompt");
	expect(message.id).not.toBe("p1");
	hermes({ type: "text_delta", id: "p1", delta: "lo" });
	expect(app.reply?.text).toBe("Hello");
	hermes({ type: "reply_end", id: "p1", text: "Hello", aborted: false });
	expect(app.reply?.done).toBe(true);
	expect(app.busy).toBe(false);
});

test("a computer-use step puts the eyes in operating, shows its screenshot, and the end of the reply clears it", async () => {
	const app = await ready();
	app.reply = { id: "p1", kind: "prompt", text: "", done: false, aborted: false, tools: [] };
	hermes({ type: "tool_start", id: "p1", toolCallId: "c1", name: "terminal", summary: "dir" });
	expect(app.eyes.activity).toBe("thinking");
	hermes({ type: "tool_start", id: "p1", toolCallId: "c2", name: "computer_use", summary: "capture" });
	expect(app.eyes.activity).toBe("operating");
	hermes({ type: "tool_end", id: "p1", toolCallId: "c2", ok: true, summary: "", image: "data:image/png;base64,AAAA" });
	expect(app.reply?.tools[1]?.image).toBe("data:image/png;base64,AAAA");
	expect(app.reply?.tools[1]?.summary).toBe("capture");
	// Between steps Hermes is thinking again.
	hermes({ type: "thinking", id: "p1" });
	expect(app.eyes.activity).toBe("thinking");
	hermes({ type: "tool_start", id: "p1", toolCallId: "c3", name: "computer_use", summary: "click [1, 2]" });
	hermes({ type: "reply_end", id: "p1", text: "", aborted: true });
	expect(app.eyes.activity).toBe("idle");
});

test("Hermes going away while it uses the computer clears the eyes", async () => {
	const app = await ready();
	app.reply = { id: "p1", kind: "prompt", text: "", done: false, aborted: false, tools: [] };
	hermes({ type: "tool_start", id: "p1", toolCallId: "c1", name: "computer_use", summary: "capture" });
	expect(app.eyes.activity).toBe("operating");
	hermes({ type: "status", state: "failed", message: "boom", retryInMs: null });
	expect(app.eyes.activity).toBe("idle");
});

test("what Hermes learned shows as a toast", async () => {
	const app = await ready();
	hermes({ type: "learned", text: "Memory updated" });
	expect(app.toast?.text).toBe("Hermes learned: Memory updated");
});

test("the thread's model is kept from model_changed", async () => {
	const app = await ready();
	expect(app.threadModel).toBe("");
	hermes({ type: "model_changed", model: "nous:kimi-k3" });
	expect(app.threadModel).toBe("nous:kimi-k3");
	hermes({ type: "model_changed", model: "" });
	expect(app.threadModel).toBe("");
});

test("slash catalog loads on ready and reloads on settings_changed", async () => {
	const app = await ready();
	results.hermes_call = {
		commands: [{ name: "/status", description: "Thread status", aliases: [], subcommands: [], kind: "command" }],
		retired: { "/paste": "Paste images directly." },
	};
	hermes({ type: "status", state: "ready", version: "0.23.6" });
	await new Promise((r) => setTimeout(r, 0));
	expect(app.slashDefinitions.some((d) => d.name === "/status")).toBe(true);

	results.hermes_call = {
		commands: [{ name: "/context", description: "Context info", aliases: [], subcommands: [], kind: "command" }],
		retired: {},
	};
	hermes({ type: "settings_changed" });
	await new Promise((r) => setTimeout(r, 0));
	expect(app.slashDefinitions.some((d) => d.name === "/context")).toBe(true);
});

test("/clear, /new, and /reset route through Odysseus clear instead of Hermes prompt", async () => {
	const app = await ready();
	for (const cmd of ["/clear", "/new", "/reset"]) {
		calls = [];
		const ok = await app.submit(cmd);
		expect(ok).toBe(true);
		expect(calls.some((c) => c.command === "hermes_call" && (c.args as { message: { type: string } }).message.type === "clear")).toBe(true);
		expect(sent()).toEqual([]);
	}
});

test("local slash actions handle windows, thinking, screenshot, stop, and /help", async () => {
	const app = await ready();
	hermes({ type: "thinking_changed", level: "low", levels: ["none", "low", "high"] });

	expect(await app.submit("/history")).toBe(true);
	expect(calls.some((c) => c.command === "open_window" && c.args?.name === "history")).toBe(true);

	expect(await app.submit("/settings model")).toBe(true);
	expect(calls.some((c) => c.command === "open_window" && c.args?.name === "settings" && c.args?.section === "model")).toBe(true);

	expect(await app.submit("/thinking high")).toBe(true);
	expect(calls.some((c) => c.command === "hermes_call" && (c.args as { message: { type: string; level?: string } }).message.level === "high")).toBe(true);

	results.screenshot = { data: "AAAA", mimeType: "image/png" };
	expect(await app.submit("/screenshot")).toBe(true);
	await Promise.resolve();
	expect(app.imageChip).toEqual({ data: "AAAA", mimeType: "image/png" });

	expect(await app.submit("/help")).toBe(true);
	expect(app.reply?.title).toBe("Slash commands");
	expect(app.reply?.text).toContain("`/clear`");

	// /stop cancels while busy and toasts when idle.
	expect(await app.submit("/stop")).toBe(true);
	expect(app.toast?.text).toContain("Nothing is running");
	app.reply = { id: "r1", kind: "prompt", text: "", done: false, aborted: false, tools: [] };
	app.busy = true;
	expect(await app.submit("/stop")).toBe(true);
	expect(sent().some((m) => m.type === "cancel")).toBe(true);
});

test("mid-turn Hermes commands are refused cleanly unless steering, while Esc dismisses slash menu first", async () => {
	const app = await ready();
	await app.summon();
	app.slashCatalog = {
		commands: [
			{ name: "/compress", description: "Compact", aliases: [], subcommands: [], kind: "command" },
			{ name: "/steer", description: "Steer reply", aliases: ["/s"], subcommands: [], kind: "command" },
		],
		retired: { "/paste": "Paste images directly." },
	};

	// Esc dismisses slash dropdown before closing the bar.
	app.setDraftInput("/co", 3);
	expect(app.slashMenuOpen).toBe(true);
	await app.escape();
	expect(app.slashMenuOpen).toBe(false);
	expect(app.mode).toBe("bar");

	// Complete inserts completion without losing bar focus.
	app.setDraftInput("/thi", 4);
	expect(app.slashMenuOpen).toBe(true);
	app.pickSlashCandidate(undefined, "complete");
	expect(app.draftText).toBe("/thinking ");

	// Enter after `/compress ` runs the bare command, not its first subcommand; an arrowed-to one is picked.
	app.slashCatalog = {
		retired: app.slashCatalog?.retired ?? {},
		commands: [...(app.slashCatalog?.commands ?? []), { name: "/tidy", description: "Tidy", aliases: [], subcommands: ["here", "all"], kind: "command", argumentMode: "mixed" }],
	};
	app.setDraftInput("/tidy ", 6);
	expect(app.slashTrigger?.bareRuns).toBe(true);
	app.pickSlashCandidate(undefined, "enter");
	await new Promise((r) => setTimeout(r, 0));
	expect(sent().some((m) => m.type === "prompt" && (m as { text?: string }).text === "/tidy")).toBe(true);
	app.setDraftInput("/tidy ", 6);
	app.moveSlashSelection(1, true);
	app.pickSlashCandidate(undefined, "enter");
	expect(app.draftText).toBe("/tidy all ");
	app.busy = false;
	calls = [];

	// Retired command warns nicely.
	expect(await app.submit("/paste")).toBe(true);
	expect(app.toast?.text).toBe("Paste images directly.");

	// Busy refuses mutating Hermes slash commands without clearing draft, while /steer sends as prompt.
	app.reply = { id: "p1", kind: "prompt", text: "", done: false, aborted: false, tools: [] };
	app.busy = true;
	app.setDraftInput("/compress", 9);
	expect(await app.submit("/compress")).toBe(false);
	expect(app.toast?.text).toContain("/compress");
	expect(sent()).toEqual([]);

	expect(await app.submit("/steer focus on tests")).toBe(true);
	expect(sent().some((m) => m.type === "prompt")).toBe(true);
});

test("Hide Odysseus menu event and /hide collapse the bar and hide to tray", async () => {
	const app = await ready();
	await app.summon();
	expect(app.mode).toBe("bar");

	for (const h of listeners.get("ui") ?? []) h({ kind: "menu", item: "hide_eyes" });
	await new Promise((r) => setTimeout(r, 0));
	expect(app.mode).toBe("pill");
	expect(calls.some((c) => c.command === "window_mode" && c.args?.mode === "pill")).toBe(true);

	await app.summon();
	calls = [];
	results.settings_set = { ...(results.settings_get as Record<string, unknown>), eyes: { ...(results.settings_get as { eyes: Record<string, unknown> }).eyes, hidden: true } };
	expect(await app.submit("/hide")).toBe(true);
	expect(app.mode).toBe("pill");
	expect(calls.some((c) => c.command === "settings_set" && (c.args?.settings as { eyes: { hidden: boolean } })?.eyes?.hidden === true)).toBe(true);

	await app.summon();
	calls = [];
	expect(await app.submit("/close")).toBe(true);
	expect(app.mode).toBe("pill");
	expect(calls.some((c) => c.command === "settings_set")).toBe(false);
});

test("stepping back from the idle bar opens the transcript without sending anything, and then scrolls it", async () => {
	const app = await ready();
	expect(app.browse(-1)).toBeNull(); // the resting pill
	await app.summon();
	expect(app.reply).toBeNull();
	expect(app.browse(1)).toBeNull(); // forward from the bar: nothing to show
	expect(app.mode).toBe("bar");
	expect(app.browse(-1)).toBe("open");
	await Promise.resolve();
	expect(app.mode).toBe("transcript");
	expect(calls.some((c) => c.command === "window_mode" && c.args?.mode === "transcript")).toBe(true);
	expect(sent().some((m) => m.type === "prompt")).toBe(false);
	expect(app.browse(-1)).toBe("scroll");
	expect(app.browse(1)).toBe("scroll");
	// It closes as the transcript always has: Ctrl+J back to the bar.
	await app.toggleTranscript();
	expect(app.mode).toBe("bar");
});

test("stepping back does nothing while the slash menu or the Hermes card has the bar", async () => {
	const app = await ready();
	await app.summon();
	app.setDraftInput("/", 1);
	expect(app.slashMenuOpen).toBe(true);
	expect(app.browse(-1)).toBeNull();
	expect(app.mode).toBe("bar");
	app.setDraftInput("", 0);
	hermes({ type: "status", state: "starting", firstRun: true });
	expect(app.browse(-1)).toBeNull();
	expect(app.mode).toBe("bar");
});

test("Continue sends 'Continue' as its own message and keeps the user's draft", async () => {
	const app = await ready();
	await app.summon();
	app.setDraftInput("half typed", 10);
	await app.continueReply();
	const prompts = sent().filter((m) => m.type === "prompt") as unknown as { text: string }[];
	expect(prompts.map((p) => p.text)).toEqual(["Continue"]);
	expect(app.draftText).toBe("half typed");
	// While a reply runs there is nothing to continue.
	calls = [];
	await app.continueReply();
	expect(sent().some((m) => m.type === "prompt")).toBe(false);
});

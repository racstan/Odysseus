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

import { describe, expect, test } from "bun:test";
import type { AddonHit, ProviderInfo, TaskInfo } from "../src/lib/protocol.ts";
import { APPROVAL_CHOICES, driverNeedsInstall, driverText, errorText, hitLabel, modelChoices, nextRunText, pageText, progressTail, providerOptions, taskLine, modelName, threadModelNote, thinkingChoices, THINKING_CHOICES } from "../src/lib/adminview.ts";

const provider = (slug: string, authenticated: boolean, models: string[] = []): ProviderInfo => ({ slug, name: slug.toUpperCase(), authenticated, current: false, models });

test("the three approval modes are named in plain words", () => {
	expect(APPROVAL_CHOICES.map((c) => [c.value, c.label])).toEqual([
		["manual", "Ask every time"],
		["smart", "Ask when risky"],
		["off", "Never ask"],
	]);
});

test("a model in use that Hermes doesn't list is still offered, first", () => {
	expect(modelChoices(provider("a", true, ["m1", "m2"]), "m2").map((o) => o.value)).toEqual(["m1", "m2"]);
	expect(modelChoices(provider("a", true, ["m1"]), "custom").map((o) => o.value)).toEqual(["custom", "m1"]);
	expect(modelChoices(undefined, "").length).toBe(0);
});

test("providers are grouped by whether Hermes can already use them", () => {
	const options = providerOptions([provider("a", true), provider("b", false)]);
	expect(options.map((o) => o.group)).toEqual(["Ready to use", "Needs sign-in"]);
	expect(options[1]?.label).toBe("B");
});

test("a next run is told as today, tomorrow or a date", () => {
	const now = new Date(2026, 11, 9, 12, 0);
	const at = (d: number, h: number) => new Date(2026, 11, d, h, 30).toISOString();
	expect(nextRunText(at(9, 18), now)).toStartWith("Today at");
	expect(nextRunText(at(10, 8), now)).toStartWith("Tomorrow at");
	expect(nextRunText(at(14, 8), now)).toContain(" at ");
	expect(nextRunText(at(14, 8), now)).not.toStartWith("Today");
	expect(nextRunText(undefined, now)).toBe("");
	expect(nextRunText("not a date", now)).toBe("");
});

test("a task's line shows its schedule and what happens next", () => {
	const now = new Date(2026, 11, 9, 12, 0);
	const task: TaskInfo = { id: "1", name: "Plants", schedule: "every 1d", paused: false, nextRun: new Date(2026, 11, 10, 8, 0).toISOString() };
	expect(taskLine(task, now)).toStartWith("every 1d · Tomorrow at");
	expect(taskLine({ ...task, paused: true }, now)).toBe("every 1d · Paused");
	expect(taskLine({ ...task, nextRun: undefined }, now)).toBe("every 1d");
});

test("hub pages and hits read plainly", () => {
	expect(pageText(2, 9)).toBe("Page 2 of 9");
	expect(pageText(1, 0)).toBe("Page 1 of 1");
	const hit: AddonHit = { name: "pdf", description: "", identifier: "x", installed: false };
	expect(hitLabel(hit)).toBe("Install");
	expect(hitLabel({ ...hit, installed: true })).toBe("Installed");
});

test("an error shows as one line", () => {
	expect(errorText(new Error("a\n  b"))).toBe("a b");
	expect(errorText("Hermes took too long to answer")).toBe("Hermes took too long to answer");
	expect(errorText("")).toBe("Something went wrong.");
});

test("the computer-use driver reads in plain words", () => {
	expect(driverText({ installed: true, version: "0.52.0", problem: null })).toBe("cua-driver 0.52.0 is installed");
	expect(driverText({ installed: true, version: null, problem: null })).toBe("cua-driver is installed");
	expect(driverText({ installed: false, version: null, problem: null })).toBe("cua-driver is not installed");
	expect(driverText({ installed: false, version: null, problem: "Repair required" })).toBe("cua-driver needs attention: Repair required");
	expect(driverNeedsInstall({ installed: false, version: null, problem: "x" })).toBe(true);
	expect(driverNeedsInstall({ installed: true, version: "1", problem: null })).toBe(false);
	expect(progressTail(["a", "b", "c", "d", "e"])).toEqual(["c", "d", "e"]);
	expect(progressTail(["a"])).toEqual(["a"]);
});

test("the thread's model shows without its provider, and Settings notes when it is not the default", () => {
	expect(modelName("nous:kimi-k3")).toBe("kimi-k3");
	expect(modelName("openrouter:x/y:free")).toBe("x/y:free");
	expect(modelName("plain")).toBe("plain");
	expect(modelName("")).toBe("");
	expect(threadModelNote("nous:kimi-k3", "opencode-go", "glm-5.4")).toBe("This chat uses kimi-k3; new chats use glm-5.4.");
	expect(threadModelNote("opencode-go:glm-5.4", "opencode-go", "glm-5.4")).toBeNull();
	expect(threadModelNote(undefined, "opencode-go", "glm-5.4")).toBeNull();
	expect(threadModelNote("nous:kimi-k3", "nous", "")).toBeNull();
});

describe("thinkingChoices", () => {
	test("offers Hermes's own levels when it gave them", () => {
		expect(thinkingChoices(["none", "low", "high"])).toEqual(["none", "low", "high"]);
	});
	test("falls back to the copy when Hermes said nothing", () => {
		expect(thinkingChoices(undefined)).toEqual(THINKING_CHOICES);
		expect(thinkingChoices([])).toEqual(THINKING_CHOICES);
	});
});
